# Build engine

Only pure domain rules exist today: the [build manifest](#build-manifest) in [`manifest.rs`](../crates/domain/src/manifest.rs) and the job lifecycle in [`job.rs`](../crates/domain/src/job.rs). There is no queue, database, worker, API or event stream yet. The state diagram is in [ARCHITECTURE.md](ARCHITECTURE.md#build-job-lifecycle).

## Build manifest

One manifest describes one build request. Example of version 1:

```json
{
  "schema_version": "1",
  "template_version": "1",
  "start_url": "https://example.test/",
  "app_name": "Example",
  "app_id": "test.example.app",
  "targets": ["windows-x64-nsis", "linux-x64-deb"]
}
```

Reading a manifest applies the same checks as creating one. Unknown fields and versions are rejected.

| Field | Accepted |
|---|---|
| `start_url` | Absolute HTTP(S) without credentials, at most 2048 bytes, HTTP on port 80 or HTTPS on 443, and no non-public address literal |
| `app_name` | 1 to 64 characters; no surrounding spaces or dots; no control, bidirectional, line-separator or zero-width-space characters; none of `< > : " / \ \| ? *`; not a Windows device name such as `CON` |
| `app_id` | Lowercase reverse-DNS, at most 127 bytes; segments start with a letter, contain only letters and digits, and are not Java reserved words; the first segment is not a Windows device name |
| `targets` | At least one eligible target, none repeated |

The size limits are initial values, not measured ones. They are domain invariants, so changing one needs a code review rather than a deployment setting.

| Target | Eligible | Reason if not |
|---|---|---|
| `windows-x64-nsis` | Yes | |
| `linux-x64-deb` | Yes | |
| `android-arm64-apk` | No | Popup denial and WebView isolation are unverified |
| `macos-x64-dmg` | No | No macOS build, signing or notarization is verified |
| `ios-arm64-ipa` | No | No iOS build, provisioning or distribution is verified |

A stored manifest naming a target that has since been blocked no longer loads, so the queue must handle that failure. Eligible means only that nothing known forbids requesting the target. It is not a support claim: see the [platform matrix](PLATFORMS.md#verification-status). No hosted worker builds any target yet.

Not yet covered, and required before a public build request is accepted:

- A hostname, including `localhost`, is accepted without DNS resolution. A manifest does not make its URL safe to fetch; the [URL validation gate](SECURITY.md#future-public-url-validation-gate-p0) still applies.
- Session-bearing URLs are not detected. `Debug` output shows only the origin, but the manifest itself keeps the whole URL.
- There is no icon or permission field, because nothing validates them yet.
- Parsing has no overall input size limit. The API must bound the request body before reading it.
- Ownership, idempotency keys, cache keys and persistence belong to the API and queue.

`BuildManifest::new_jobs` creates one queued job per target. The caller chooses each job's signing requirement, so a submitted manifest cannot turn signing off.

## Job lifecycle

One `BuildJob` covers one target platform. A build request owns one job per selected target, so a failed target leaves the others alone.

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
