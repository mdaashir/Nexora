# Build engine

Only the job lifecycle rules exist today, in [`crates/domain/src/job.rs`](../crates/domain/src/job.rs). There is no queue, database, worker, build request or event stream yet. The state diagram is in [ARCHITECTURE.md](ARCHITECTURE.md#build-job-lifecycle).

## Job lifecycle

One `BuildJob` covers one target platform. A build request will own one job per selected target, so a failed target leaves the others alone.

| Rule | Behavior |
|---|---|
| Order | `Preparing → Building → Packaging → Signing → Verifying → Completed`, one step at a time |
| Skipped stage | Only `Signing`, and only for a job created with `SigningRequirement::NotRequired`. Its artifact must be labelled unsigned |
| Completion | Only from `Verifying`. The caller publishes the verified artifact first |
| Transient failure or lost lease | Back to `Queued` while attempts remain, otherwise `Failed` |
| Permanent failure | `Failed` at once |
| Cancellation | Allowed while queued or running |
| Final states | `Completed`, `Failed`, `Canceled`. A user's retry creates a new job |

Artifact expiry is not a job state. It belongs to the artifact's own lifecycle, which is not implemented.

## Stale workers and repeated messages

`claim` returns an `Attempt`. Every later report from the worker carries it. After a requeue the old attempt is refused, including in the interval before another worker claims the job, so a slow worker cannot complete a job it has lost.

Delivery is at least once, so repeating an accepted report returns `AlreadyApplied` and changes nothing. A refused call never changes the job. Once an attempt has ended, a second failure report for it is ignored even if it names a different failure kind: the first report recorded wins, and a permanent fault then recurs on the next, still bounded, attempt.

## What the queue must add

- Apply each transition atomically against the stored job, by row lock or compare-and-set. The domain type cannot resolve two callers holding separate copies, such as cancellation racing completion.
- Time leases and heartbeats, and report an expired lease as a transient failure of the attempt it observed.
- Persist and restore jobs. There is deliberately no restoring constructor yet; it should arrive with the schema and validate the stored state.
- Read the attempt limit (`MAX_BUILD_ATTEMPTS`) from validated configuration.
- Publish artifacts atomically with the `Completed` transition, so that an attempt that has gone stale cannot leave an artifact visible.
- Signal workers to stop process trees on cancellation, and record sequenced job events for progress reporting.
