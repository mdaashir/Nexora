//! The lifecycle of one platform build, independent of any queue or database.
//!
//! The rules live here so that a future queue only has to persist the result.
//! It must apply each call under a lock or compare-and-set on the job's row:
//! this type decides which transition is legal, not which caller got there first.
//! Lease timing and heartbeats also belong to the queue.

use std::num::NonZeroU32;
use thiserror::Error;

/// A phase that only a worker holding the current attempt can be in.
///
/// Variants are declared in execution order, which the derived ordering uses to
/// recognise a repeated report of an earlier stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Setting up the isolated workspace and template.
    Preparing,
    /// Compiling the application.
    Building,
    /// Producing the installable package.
    Packaging,
    /// Signing the package. Unsigned jobs never enter this stage.
    Signing,
    /// Checking the package before it is published.
    Verifying,
}

/// Where a job is in its lifecycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobState {
    /// Waiting for a worker, either for the first time or after a transient failure.
    Queued,
    /// Claimed by a worker.
    Running(Stage),
    /// The verified artifact was published. Final.
    Completed,
    /// The build failed permanently or used all its attempts. Final.
    Failed,
    /// The owner canceled the job. Final.
    Canceled,
}

/// Whether the job's package must be signed before verification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SigningRequirement {
    /// `Signing` is mandatory.
    Required,
    /// `Signing` is skipped; the artifact must be labelled unsigned.
    NotRequired,
}

/// Identifies one claim of a job, so reports from an earlier claim are rejected.
///
/// It is only meaningful for the job that issued it. Only [`BuildJob::claim`]
/// creates one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attempt(NonZeroU32);

impl Attempt {
    /// The one-based attempt number.
    pub fn number(self) -> u32 {
        self.0.get()
    }
}

/// Whether trying the same build again could succeed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    /// For example a lost worker or an interrupted download.
    Transient,
    /// For example an input the template cannot build.
    Permanent,
}

/// What an accepted call did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The job changed and the change should be persisted.
    Applied,
    /// The call repeated something already recorded; nothing changed.
    AlreadyApplied,
}

/// Why a call was refused. A refused call never changes the job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum JobError {
    /// Only a queued job can be claimed.
    #[error("job is not queued (state: {0:?})")]
    NotQueued(JobState),
    /// The reporting worker no longer owns the job and must stop.
    #[error("attempt is no longer current")]
    StaleAttempt,
    /// The job reached a final state that this call cannot change.
    #[error("job already finished (state: {0:?})")]
    Finished(JobState),
    /// The stage would skip work, or does not exist for this job.
    #[error("cannot move from {from:?} to {to:?}")]
    InvalidTransition {
        /// The state the job stays in.
        from: JobState,
        /// The stage that was refused.
        to: Stage,
    },
    /// Completion was reported before the job reached `Verifying`.
    #[error("job has not been verified (state: {0:?})")]
    NotVerified(JobState),
}

/// The lifecycle of a single target platform's build.
///
/// Sibling targets of one build request are separate jobs, so one failing does
/// not affect the others. Retrying a `Failed` or `Canceled` target on the
/// user's request means creating a new job.
#[derive(Debug, PartialEq, Eq)]
pub struct BuildJob {
    state: JobState,
    signing: SigningRequirement,
    max_attempts: NonZeroU32,
    // The latest claim; `None` until the first one.
    attempt: Option<Attempt>,
}

impl BuildJob {
    /// Create a queued job. `max_attempts` includes the first attempt.
    pub const fn new(signing: SigningRequirement, max_attempts: NonZeroU32) -> Self {
        Self {
            state: JobState::Queued,
            signing,
            max_attempts,
            attempt: None,
        }
    }

    /// The current state.
    pub fn state(&self) -> JobState {
        self.state
    }

    /// Give a queued job to a worker and start the next attempt.
    pub fn claim(&mut self) -> Result<Attempt, JobError> {
        if self.state != JobState::Queued {
            return Err(JobError::NotQueued(self.state));
        }
        let number = match self.attempt {
            // `fail` only requeues below `max_attempts`, so this cannot saturate.
            Some(Attempt(previous)) => previous.saturating_add(1),
            None => NonZeroU32::MIN,
        };
        let attempt = Attempt(number);
        self.attempt = Some(attempt);
        self.state = JobState::Running(Stage::Preparing);
        Ok(attempt)
    }

    /// Record that the worker entered `to`.
    ///
    /// Only the immediately following stage is accepted. A repeat of the current
    /// or an earlier stage is `AlreadyApplied`, because delivery is at least once.
    pub fn advance(&mut self, attempt: Attempt, to: Stage) -> Result<Outcome, JobError> {
        self.check_current(attempt)?;
        let refused = JobError::InvalidTransition {
            from: self.state,
            to,
        };
        // An unsigned job has no `Signing` stage, so it is never an earlier one.
        // A worker that lost the job still hears why, not that the stage is wrong.
        let skipped = to == Stage::Signing && self.signing == SigningRequirement::NotRequired;
        match self.state {
            JobState::Running(_) | JobState::Completed if skipped => Err(refused),
            JobState::Running(current) if to <= current => Ok(Outcome::AlreadyApplied),
            JobState::Running(current) if self.stage_after(current) == Some(to) => {
                self.state = JobState::Running(to);
                Ok(Outcome::Applied)
            }
            JobState::Running(_) => Err(refused),
            JobState::Completed => Ok(Outcome::AlreadyApplied),
            JobState::Queued => Err(JobError::StaleAttempt),
            JobState::Failed | JobState::Canceled => Err(JobError::Finished(self.state)),
        }
    }

    /// Record successful publication.
    ///
    /// The caller must verify and atomically publish the artifact first; this
    /// type cannot observe either.
    pub fn complete(&mut self, attempt: Attempt) -> Result<Outcome, JobError> {
        self.check_current(attempt)?;
        match self.state {
            JobState::Running(Stage::Verifying) => {
                self.state = JobState::Completed;
                Ok(Outcome::Applied)
            }
            JobState::Running(_) => Err(JobError::NotVerified(self.state)),
            JobState::Completed => Ok(Outcome::AlreadyApplied),
            JobState::Queued => Err(JobError::StaleAttempt),
            JobState::Failed | JobState::Canceled => Err(JobError::Finished(self.state)),
        }
    }

    /// Record that an attempt failed, or that its lease was lost.
    ///
    /// A transient failure requeues the job while attempts remain. Once an
    /// attempt has ended, later failure reports for it are `AlreadyApplied`,
    /// even if they give a different [`FailureKind`].
    pub fn fail(&mut self, attempt: Attempt, kind: FailureKind) -> Result<Outcome, JobError> {
        self.check_current(attempt)?;
        match self.state {
            JobState::Running(_) => {
                let retry =
                    kind == FailureKind::Transient && attempt.number() < self.max_attempts.get();
                self.state = if retry {
                    JobState::Queued
                } else {
                    JobState::Failed
                };
                Ok(Outcome::Applied)
            }
            JobState::Queued | JobState::Failed => Ok(Outcome::AlreadyApplied),
            JobState::Completed | JobState::Canceled => Err(JobError::Finished(self.state)),
        }
    }

    /// Cancel a queued or running job on the owner's request.
    ///
    /// The caller authorizes the owner. A worker learns of the cancellation when
    /// its next report is refused, and the queue should also signal it to stop.
    pub fn cancel(&mut self) -> Result<Outcome, JobError> {
        match self.state {
            JobState::Queued | JobState::Running(_) => {
                self.state = JobState::Canceled;
                Ok(Outcome::Applied)
            }
            JobState::Canceled => Ok(Outcome::AlreadyApplied),
            JobState::Completed | JobState::Failed => Err(JobError::Finished(self.state)),
        }
    }

    fn check_current(&self, attempt: Attempt) -> Result<(), JobError> {
        if self.attempt == Some(attempt) {
            Ok(())
        } else {
            Err(JobError::StaleAttempt)
        }
    }

    fn stage_after(&self, current: Stage) -> Option<Stage> {
        match current {
            Stage::Preparing => Some(Stage::Building),
            Stage::Building => Some(Stage::Packaging),
            Stage::Packaging => Some(match self.signing {
                SigningRequirement::Required => Stage::Signing,
                SigningRequirement::NotRequired => Stage::Verifying,
            }),
            Stage::Signing => Some(Stage::Verifying),
            Stage::Verifying => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAGES: [Stage; 5] = [
        Stage::Preparing,
        Stage::Building,
        Stage::Packaging,
        Stage::Signing,
        Stage::Verifying,
    ];

    fn job(signing: SigningRequirement, max_attempts: u32) -> BuildJob {
        BuildJob::new(signing, NonZeroU32::new(max_attempts).unwrap())
    }

    fn path(signing: SigningRequirement) -> Vec<Stage> {
        STAGES
            .into_iter()
            .filter(|stage| signing == SigningRequirement::Required || *stage != Stage::Signing)
            .collect()
    }

    /// A claimed job that has reached `target` by the legal route.
    fn running_at(signing: SigningRequirement, target: Stage) -> (BuildJob, Attempt) {
        let mut job = job(signing, 3);
        let attempt = job.claim().unwrap();
        for stage in path(signing).into_iter().skip(1) {
            if stage > target {
                break;
            }
            job.advance(attempt, stage).unwrap();
        }
        assert_eq!(job.state(), JobState::Running(target));
        (job, attempt)
    }

    #[test]
    fn signed_and_unsigned_jobs_complete_by_their_own_stages() {
        for signing in [
            SigningRequirement::Required,
            SigningRequirement::NotRequired,
        ] {
            let (mut job, attempt) = running_at(signing, Stage::Verifying);
            assert_eq!(job.complete(attempt), Ok(Outcome::Applied));
            assert_eq!(job.state(), JobState::Completed);
        }
    }

    #[test]
    fn every_stage_pair_advances_only_to_the_next_stage() {
        for signing in [
            SigningRequirement::Required,
            SigningRequirement::NotRequired,
        ] {
            let stages = path(signing);
            for (index, &current) in stages.iter().enumerate() {
                for to in STAGES {
                    let (mut job, attempt) = running_at(signing, current);
                    let result = job.advance(attempt, to);
                    let refused = Err(JobError::InvalidTransition {
                        from: JobState::Running(current),
                        to,
                    });
                    let (expected, state) = if !stages.contains(&to) {
                        (refused, current)
                    } else if to <= current {
                        (Ok(Outcome::AlreadyApplied), current)
                    } else if stages.get(index + 1) == Some(&to) {
                        (Ok(Outcome::Applied), to)
                    } else {
                        (refused, current)
                    };
                    assert_eq!(result, expected, "{signing:?}: {current:?} to {to:?}");
                    assert_eq!(job.state(), JobState::Running(state));
                }
            }
        }
    }

    #[test]
    fn completion_requires_verification_and_is_idempotent() {
        let (mut job, attempt) = running_at(SigningRequirement::Required, Stage::Signing);
        assert_eq!(
            job.complete(attempt),
            Err(JobError::NotVerified(JobState::Running(Stage::Signing)))
        );

        job.advance(attempt, Stage::Verifying).unwrap();
        job.complete(attempt).unwrap();
        assert_eq!(job.complete(attempt), Ok(Outcome::AlreadyApplied));
        assert_eq!(
            job.advance(attempt, Stage::Verifying),
            Ok(Outcome::AlreadyApplied)
        );
        assert_eq!(
            job.fail(attempt, FailureKind::Permanent),
            Err(JobError::Finished(JobState::Completed))
        );
        assert_eq!(job.cancel(), Err(JobError::Finished(JobState::Completed)));
        assert_eq!(job.claim(), Err(JobError::NotQueued(JobState::Completed)));
        assert_eq!(job.state(), JobState::Completed);
    }

    #[test]
    fn a_running_job_cannot_be_claimed_twice() {
        let mut job = job(SigningRequirement::Required, 3);
        job.claim().unwrap();
        assert_eq!(
            job.claim(),
            Err(JobError::NotQueued(JobState::Running(Stage::Preparing)))
        );
    }

    #[test]
    fn transient_failures_requeue_until_attempts_are_exhausted() {
        let mut job = job(SigningRequirement::Required, 3);
        for number in 1..=3 {
            let attempt = job.claim().unwrap();
            assert_eq!(attempt.number(), number);
            assert_eq!(
                job.fail(attempt, FailureKind::Transient),
                Ok(Outcome::Applied)
            );
            assert_eq!(
                job.fail(attempt, FailureKind::Transient),
                Ok(Outcome::AlreadyApplied)
            );
            let expected = if number < 3 {
                JobState::Queued
            } else {
                JobState::Failed
            };
            assert_eq!(job.state(), expected);
        }
        assert_eq!(job.claim(), Err(JobError::NotQueued(JobState::Failed)));
        assert_eq!(job.cancel(), Err(JobError::Finished(JobState::Failed)));
    }

    #[test]
    fn a_permanent_failure_is_final_on_the_first_attempt() {
        let (mut job, attempt) = running_at(SigningRequirement::Required, Stage::Building);
        job.fail(attempt, FailureKind::Permanent).unwrap();
        assert_eq!(job.state(), JobState::Failed);
        assert_eq!(
            job.advance(attempt, Stage::Packaging),
            Err(JobError::Finished(JobState::Failed))
        );
        assert_eq!(
            job.complete(attempt),
            Err(JobError::Finished(JobState::Failed))
        );
    }

    #[test]
    fn an_earlier_attempt_cannot_change_a_requeued_or_reclaimed_job() {
        let (mut job, stale) = running_at(SigningRequirement::NotRequired, Stage::Verifying);
        job.fail(stale, FailureKind::Transient).unwrap();

        // Requeued but not yet reclaimed: the old worker still cannot publish.
        assert_eq!(job.complete(stale), Err(JobError::StaleAttempt));
        assert_eq!(
            job.advance(stale, Stage::Verifying),
            Err(JobError::StaleAttempt)
        );
        assert_eq!(job.state(), JobState::Queued);

        let current = job.claim().unwrap();
        assert_eq!(job.complete(stale), Err(JobError::StaleAttempt));
        assert_eq!(
            job.advance(stale, Stage::Building),
            Err(JobError::StaleAttempt)
        );
        assert_eq!(
            job.fail(stale, FailureKind::Permanent),
            Err(JobError::StaleAttempt)
        );
        assert_eq!(job.state(), JobState::Running(Stage::Preparing));
        assert_eq!(job.advance(current, Stage::Building), Ok(Outcome::Applied));
    }

    #[test]
    fn a_worker_that_lost_the_job_hears_why_even_for_a_skipped_stage() {
        let (mut job, attempt) = running_at(SigningRequirement::NotRequired, Stage::Building);
        job.fail(attempt, FailureKind::Transient).unwrap();
        assert_eq!(
            job.advance(attempt, Stage::Signing),
            Err(JobError::StaleAttempt)
        );

        job.cancel().unwrap();
        assert_eq!(
            job.advance(attempt, Stage::Signing),
            Err(JobError::Finished(JobState::Canceled))
        );
    }

    #[test]
    fn cancellation_is_final_for_queued_and_running_jobs() {
        let mut queued = job(SigningRequirement::Required, 3);
        assert_eq!(queued.cancel(), Ok(Outcome::Applied));
        assert_eq!(queued.cancel(), Ok(Outcome::AlreadyApplied));
        assert_eq!(queued.claim(), Err(JobError::NotQueued(JobState::Canceled)));

        let (mut running, attempt) = running_at(SigningRequirement::Required, Stage::Verifying);
        running.cancel().unwrap();
        let finished = Err(JobError::Finished(JobState::Canceled));
        assert_eq!(running.complete(attempt), finished);
        assert_eq!(running.advance(attempt, Stage::Verifying), finished);
        assert_eq!(running.fail(attempt, FailureKind::Transient), finished);
        assert_eq!(running.state(), JobState::Canceled);
    }
}
