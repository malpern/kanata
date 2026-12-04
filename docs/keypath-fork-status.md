# Kanata upstream strategy for KeyPath

Updated December 3, 2026. This page tracks the patches on
[`malpern/kanata:keypath/bundled`](https://github.com/malpern/kanata/tree/keypath/bundled).

## Current baseline

- The December rebase brought `keypath/bundled` onto Kanata's v1.13 prerelease
  baseline (`5aa179d`). The fork integrated it in `e9e4ab7` and subsequently
  added the `CapsWordChanged` event (`0a3dca4`).
- KeyPath embeds Kanata in a user-session worker. The app uses an
  authenticated Unix-domain socket for control and event subscriptions.
  The session runtime has retired VirtualHID output.
  [Control channel (ADR-046)](https://github.com/malpern-labs/KeyPath/blob/master/docs/adr/adr-046-session-engine-control-channel.md)
  · [Retired runtime (ADR-045)](https://github.com/malpern-labs/KeyPath/blob/master/docs/adr/adr-045-retire-privileged-runtime-stack.md)
- Two upstream PRs are open. Both passed all five CI checks and are awaiting
  maintainer review. Hold further submissions until we hear back.
  [#2261, gamepad build fix](https://github.com/jtroo/kanata/pull/2261)
  · [#2262, simulator JSON](https://github.com/jtroo/kanata/pull/2262)

## Upstream submission order

Send changes that help other Kanata users upstream so the fork has fewer
patches to maintain. Use maintainer feedback to adjust the order and scope.

| Wave | Change | Status or prerequisite |
| --- | --- | --- |
| 1 | Fix the gamepad caller in the `passthru_ahk` build | [#2261](https://github.com/jtroo/kanata/pull/2261) is open. The regression came from [#2233](https://github.com/jtroo/kanata/pull/2233). |
| 1 | Add simulator `--json` and canonical key names (`2f53ae5`) | [#2262](https://github.com/jtroo/kanata/pull/2262) is open, with layer events and multi-file output. |
| 1 | Show vendor and product IDs in macOS `--list` output (`baa868c`) | Next submission. Mirrors the [Linux VID:PID change](https://github.com/jtroo/kanata/pull/1857). |
| 2 | Add a reason to tap-hold activation events (`9c90a31`) | Use upstream's keylogging permission and event subscriptions. |
| 2 | Add the key-input event (`0771123`, subscription changes in `e109d6b`) | Use the same permission and subscription rules. |
| 2 | Add chord and tap-dance resolution events (`0db4cb0`) | Re-propose [#2077](https://github.com/jtroo/kanata/pull/2077) with those rules. We closed the earlier PR ourselves. |
| 2 | Report and query input-grab status (`a4584a9`, `fc0b057`, part of `e03bde1`) | Include the `kanata msg input-grab` command. Status can be available without keylogging permission. |
| 3 | Offer the control protocol over a Unix-domain socket (`93b4fa4` through `e99c44f`) | Open an issue first. Propose an owner-only socket and same-user peer check. Keep KeyPath's session checks in the fork. |
| 3 | Improve macOS stuck-key recovery and report processing delays (`666b7a4`, `7ce4289`, `22159c8`) | Collect data showing when the fault occurs and whether recovery helps. |
| Later | Revisit managed repeat (`699e7cf` through `34db949`, `4a15027`) | The maintainer was waiting for another user to test [#2070](https://github.com/jtroo/kanata/pull/2070). Get that evidence before resubmitting. |

Upstream added the [keylogging permission gate](https://github.com/jtroo/kanata/pull/2235)
as a prerequisite for more typing events. For command-dependent branching,
the [maintainer's feedback on cmd-fork](https://github.com/jtroo/kanata/pull/2068)
points toward extending `switch`.

## Patches to keep in the fork

| Patch | Why KeyPath carries it |
| --- | --- |
| Embedded mapped-input query, explicit source keys, and embedded input policy (`371710d`, `2f57bec`, `137a922`) | The session worker needs these APIs when it embeds Kanata. Revisit if another host needs them. |
| Host passthrough repeats (`910bc97`) | The KeyPath host handles this output path. |
| Session policy, owner PID and audit-token peer checks (`cd10040` and policy changes in `93b4fa4`) | These enforce the launch and peer requirements of the signed KeyPath app. |
| `Kanata::set_host_allows_keylogging` (`e109d6b`) | The host enables typing events on its authenticated socket. Decide whether to include this hook after discussing the socket proposal. |
| `CapsWordChanged` notification (`0a3dca4`) | The fork carries the event. Its upstream submission is still to be decided. |

## Candidates for removal

Confirm whether any session-runtime build still depends on these paths before
removing them.

- The 120-second VirtualHID readiness wait (`043639a`).
- Output recovery and the output-loss portion of managed-repeat suspension
  (`45363be`, part of `4a15027`).
- DriverKit report-boundary preservation and the dependency pin
  (`bb5df3f`, `9c860c4`). Kanata and the KeyPath bridge pin the same
  [DriverKit revision](https://github.com/malpern/driverkit/commit/9fcaf6fe5af0059466afcd4d6c9713fd10c0216c).
  Change both together if the pin is removed.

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
