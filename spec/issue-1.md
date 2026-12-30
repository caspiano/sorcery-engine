# Issue 1 and the follow-up work

[The report](https://github.com/caspiano/sorcery-engine/issues/1) starts from
`4a0fa6c`. The reviewed fork ends at
[5a899d7](https://github.com/msull00/sorcery-engine/commit/5a899d74f32baffe9d5b80bc2dcd3b9c594e9987).
This is a comparison of behavior in the combined engine. Some fixes were
already present and several commit IDs changed during integration.

[The item register](audit/issue-1.tsv) maps each change to the current
fully qualified regression names. Each row identifies a source commit.
For the ten reported gaps the commit identifies the change that addressed
the gap. Run the following from the repository root.

```sh
python3 verification/evidence.py --run-issue-1
```

| Items | Count | What to look up |
| --- | ---: | --- |
| `fix-01` through `fix-42` | 42 | The original numbered list, in issue order |
| `follow-up-01` through `follow-up-41` | 41 | Related work in the original 89 commits, including crash regressions |
| `ruling-1` through `ruling-6` | 6 | Card-specific readings listed below |
| `later-01` through `later-90` | 90 | Later fork commits through the Humming Hummocks and Empyrean recursion fix |
| `gap-01` through `gap-10` | 10 | The author's original open cases, in issue order |

The register includes all 272 test names added between the fork base and
tip. It also includes changed assertions, replacement tests and regressions
written during integration. Shared examples run once. The command checks
that each registered name appears as a passing result. The [Codex
review](codex.md) tracks wider properties separately. A green issue suite
alone cannot establish coverage of every interaction.

## Readings for review

The following decisions describe how the engine handles the examples.
Where the publisher gives only a general rule or an analogy, the decision
remains an interpretation.

| Item | Reading and reason |
| --- | --- |
| 1 | A [void square](https://sorcerytcg.com/codex/8371e6b3-dee7-4881-aa6b-063781c97be3) is its own location. Phase Assassin enters a new void location when moving between two void squares. Summoning there also counts. Remaining in place does not. |
| 40 | Coy Nixie's controller chooses an equally close step, following the [Lure FAQ](https://sorcerytcg.com/cards/lure). |
| 41 | Imposter can use the Deathspeaker mask to copy a dead minion. This is an in-game ability outside the [setup exception](https://sorcerytcg.com/cards/imposter). |
| 42 | The Saracens' additional permission leaves the ordinary allied placement available, even with an enemy present. |
| Abaddon Succubus | The arrival can kill the lured minion. The remaining healing instruction still resolves after that interruption under [Splitting Events](https://sorcerytcg.com/codex/081fc13c-49fb-4893-90c1-1ba5324e6241?sub=1c214da0a0a8). |
| Maelström | Start in the same [body of water](https://sorcerytcg.com/codex/1122beef-02de-47bd-9aa6-8c471d03fdda). Take one legal orthogonal [step](https://sorcerytcg.com/codex/0f53b70d-d13a-4982-8c16-20bb4ab1aa9d) closer. A surfaced minion may land on land. For a minion immediately northwest of the site, the controller of Maelström chooses east or south when both work, following Lure. A sole legal step is automatic. All destinations are chosen before moving the group. |
| Rubble | Destroyed [Rubble](https://sorcerytcg.com/codex/1a435965-bf30-4c8e-8cd7-086e1ae44017) is replaced by a fresh token. It retains neither the previous controller nor flooding. |
| Slide | Choose a direction and move as far as possible. A blocked direction can move zero steps and the independent draw still happens. |
| Tusslin' Trolls | [Adjacent](https://sorcerytcg.com/codex/1d3363e4-3b12-46fb-99d9-f4319967f484) includes the current square. The Trolls can select themselves even when another minion is eligible. Choose the target before rolling. |
| Megamoeba | A Giant becoming Megamoeba keeps its four locations, four power and any equipment still in reach. The later ruling supersedes the earlier one-square expectation. A transformation that actually loses contact with equipment still drops it. |
