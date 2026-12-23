# Kanata upstream strategy for KeyPath

Updated December 23, 2026. This page tracks the patches on
[`malpern/kanata:keypath/bundled`](https://github.com/malpern/kanata/tree/keypath/bundled).

## Current baseline

- The current stack starts at upstream main `224077f` (Kanata 1.13.0).
  It retains the session bridge, managed repeat, Caps Word events, snapshot
  query and physical trigger from the integration at `423a43e`.
- KeyPath embeds Kanata in a user-session worker. The app uses an
  authenticated Unix-domain socket for control and event subscriptions.
  The session runtime has retired VirtualHID output.
  [Control channel (ADR-046)](https://github.com/malpern-labs/KeyPath/blob/master/docs/adr/adr-046-session-engine-control-channel.md)
  · [Retired runtime (ADR-045)](https://github.com/malpern-labs/KeyPath/blob/master/docs/adr/adr-045-retire-privileged-runtime-stack.md)
- Upstream supplies the Windows gamepad cleanup, simulator JSON and macOS
  VID:PID listing. The replay excludes `2f53ae5` and `baa868c` and keeps
  the event subscription changes from `366671a` without its gamepad hunk.
- Upstream also supplies tap-hold decision reasons. The replay drops the
  fork's `1d79f37` implementation and keeps KeyPath's key-input, chord and
  tap-dance events on the host's authenticated subscriptions.

## Upstream submission order

Send changes that help other Kanata users upstream so the fork has fewer
patches to maintain. Use maintainer feedback to adjust the order and scope.

| Wave | Change | Status or prerequisite |
| --- | --- | --- |
| 1 | Fix the gamepad caller in the `passthru_ahk` build | [#2261](https://github.com/jtroo/kanata/pull/2261) merged as `e7be2c2`. |
| 1 | Add simulator `--json` and canonical key names (`2f53ae5`) | [#2262](https://github.com/jtroo/kanata/pull/2262) merged as `c80b333`. |
| 1 | Show vendor and product IDs in macOS `--list` output (`baa868c`) | [#2263](https://github.com/jtroo/kanata/pull/2263) merged as `a01c1d8`. |
| 2 | Add a reason to tap-hold activation events (`1d79f37`) | [#2277](https://github.com/jtroo/kanata/pull/2277) merged as `224077f`. |
| 2 | Add the key-input event (`3fde082`, subscription changes in `366671a`) | Use the same permission and subscription rules. |
| 2 | Add chord and tap-dance resolution events (`0782a95`) | Re-propose [#2077](https://github.com/jtroo/kanata/pull/2077) with those rules. We closed the earlier PR ourselves. |
| 3 | Offer the control protocol over a Unix-domain socket (`11f0eec` through `22e94bc`) | Open an issue first. Propose an owner-only socket and same-user peer check. Keep KeyPath's session checks in the fork. |
| 3 | Improve macOS stuck-key recovery and report processing delays (`4c20cb6`, `ae1a2de`, `3a9119e`) | Collect data showing when the fault occurs and whether recovery helps. |
| Later | Revisit managed repeat (`4e73108` through `e204c8f`, `a66ccd2`) | The maintainer was waiting for another user to test [#2070](https://github.com/jtroo/kanata/pull/2070). Get that evidence before resubmitting. |

Upstream added the [keylogging permission gate](https://github.com/jtroo/kanata/pull/2235)
as a prerequisite for more typing events. For command-dependent branching,
the [maintainer's feedback on cmd-fork](https://github.com/jtroo/kanata/pull/2068)
points toward extending `switch`.

## Patches to keep in the fork

| Patch | Why KeyPath carries it |
| --- | --- |
| Embedded mapped-input query, explicit source keys, and embedded input policy (`8a01c58`, `8283ac7`, `45faa2d`) | The session worker needs these APIs when it embeds Kanata. Revisit if another host needs them. |
| Host passthrough repeats (`d9c28d0`) | The KeyPath host handles this output path. |
| Session policy, owner PID and audit-token peer checks (`22e94bc` and policy changes in `11f0eec`) | These enforce the launch and peer requirements of the signed KeyPath app. |
| `Kanata::set_host_allows_keylogging` (`366671a`) | The host enables typing events on its authenticated socket. Decide whether to include this hook after discussing the socket proposal. |
| `CapsWordChanged` notification (`0f480f1`) | The fork carries the event. Its upstream submission is still to be decided. |

## Retired runtime cleanup

- Removed the fork's InputGrab notification, cached status, request, subscription,
  CLI query and device-name tracking (`36e3dec`, `a70f7a9`, part of `366671a`).
  The embedded host starts the processing loop directly. Only the native
  event loop ever populated that cache. Session health comes from the worker.
- Reverted `faaab98` to upstream's 10-second readiness wait. Upstream still
  releases input on output loss or lock and reclaims devices after recovery.
- Removed the passthrough backend's no-op suspension hooks. Keep native
  suspension and timer clearing (`b44d86f`, `a66ccd2`) while standalone
  managed repeat can synthesize presses during a disconnect. The simulator
  exercises suspension in the managed-repeat tests.
- Keep `2e3a34f` for event ordering in the shared macOS processing loop and
  the [DriverKit pin](https://github.com/malpern/driverkit/commit/9fcaf6fe5af0059466afcd4d6c9713fd10c0216c)
  (`a733951`). Its native changes preserve HID report boundaries and reconnect
  state. Verify both with a standalone keyboard before switching to crates.io.
  Kanata itself depends on DriverKit on macOS. KeyPath uses Core Graphics I/O.

## How to submit an upstream PR

1. Use a dedicated worktree based on current `upstream/main`. Publish the
   topic branch on `malpern/kanata` and target `jtroo/kanata:main`.
2. Reproduce a bug on plain upstream first. For a feature, show the use case
   and provide a repeatable example.
3. Use the [upstream PR template](../.github/pull_request_template.md), including
   its checklist and line wrapping. Include KeyPath context when it explains
   the change.
4. Check formatting, run Clippy with warnings treated as errors, and test the
   relevant feature combinations. Wait for a maintainer response before the
   next submission unless the project owner changes the order.
5. Drop a fork patch at the next rebase once upstream provides equivalent
   behavior.

## Maintaining the bundled branch

1. Advance `keypath/bundled` by fast-forward only. After rebasing patches on
   `upstream/main`, create a merge commit with the old bundled head and the
   rebased head as parents. Use the rebased tree, as in `e9e4ab7`.
2. Rebase at upstream releases or after an upstream contribution merges.
   For an engine update, run the Kanata workspace tests with `tcp_server`, the
   KeyPath bridge tests with `passthru-output-spike`, KeyPath's
   `Scripts/build-kanata-host-bridge.sh` load check, and the full KeyPath suite.
3. Update KeyPath's `Scripts/verify-kanata-host-bridge.py` whenever the bridge's
   C calling interface changes. The load check calls the bridge directly
   through `ctypes`.
4. Deploy with `KEYPATH_QUICK_DEPLOY_BUILD_SCOPE=full` after a Kanata update so
   the app and the installed host bridge use the same interface.

The [July 2026 fork status](https://github.com/malpern/kanata/blob/79bd7fabb7bbb42315864dda7e364f5eafee2630/docs/keypath-fork-status.md)
preserves the earlier validation results and artifact hashes for that build.
