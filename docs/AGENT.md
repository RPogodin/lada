# Write music with an agent

Lada’s standalone app and its Model Context Protocol server can work on the same score. You can point to notes, ask for variations, hear each take and accept just the bars you like. You supply an MCP client and a model. Local editing works without either.

## Connect a local agent

Install the app in its permanent location first. Open **MCP** in Lada and choose the connection panel. Copy the generated configuration for your client. It contains the path to the running app and your workspace. Start with **review-only**. The client can read the music, prepare edits and propose takes. You decide what to apply.

For a first sound, choose **Rift · Proposals only**. Try “Give my line a short electric attack that turns into a quiet choir. Make a second version that fits the short notes better. Compare them on those same notes.” The [Rift workflow](MCP.md#rift-mcp) also works on empty tracks with an example riff. To work directly in a DAW, [share just the instrument window](MCP.md#vst3-mcp).

For precise control over waves and intervals, choose **Wave · Proposals only**. In the first task, try “Keep my notes intact. Give me a soft attack and a sharper alternative for the current part. Compare both in the same bar and send two Wave drafts.” Use [Wave MCP](MCP.md#wave-mcp) to explore the controls. The Wave server can also audition a chord on a track with no written notes. To hear the same notes on two draft sounds in one file, use `wave_audition` with the first ID in `compare_to` and the second in `draft_id`. Submit each single-track sound as its own take. The musician can then play the proposals directly from **MCP → Wave**. To try your own sounds, ask for `wave_search` with `saved: true`. In **Wave · Apply and save**, `wave_save` adds a new library copy without changing the track.

For a standard installation in `/Applications`, a client that accepts `mcpServers` can use this entry.

```json
{
  "mcpServers": {
    "lada": {
      "command": "/Applications/Lada.app/Contents/MacOS/edo",
      "args": ["mcp", "--review-only"]
    }
  }
}
```

Restart the client connection, then ask for the current project title, tuning and track names. If they differ, check that the GUI and server share the same `--workspace`. Each Lada Roll instance lives in a DAW project. Use a portable `.lada` file to move a score between the plug-in and the standalone app.

## Give the agent a phrase

Select a few notes or loop a bar. Open **MCP** and send a brief. Specify what must remain recognizable and what the agent may change. The agent can inspect selected note IDs, the target track and the exact tick range.

> Keep the first two attacks and the last note. In this 24 EDO phrase, write two endings. Let one pass through a quarter-tone neighbor. Give the other a rest before the last attack. Keep the bass unchanged. Propose both takes for comparison.

Use the buttons above the map to compare without scrolling. Press **1** for the original, **2** through **5** for up to four proposals and **0** to stop. The highlighted name follows the map. You can type numbers normally while writing feedback.

Click **Map** to inspect a take. Compare the tuning names first. The summary shows signed pitch changes for up to three notes, or the largest distance in cents when more notes moved. A **peak** can come from a bend even if the attack stayed in tune. The measurement compares each full note at matching fractions of its duration.

Ask for note IDs or bar positions with the explanation. Paste a note ID such as `#42` into **⌘K** to find it.

## Build a part from takes

Open the proposals and hear the original before listening to the alternatives. Use the same passage and accompaniment. In the assembly view choose the destination, choose the source track for each candidate and drag across a lane to take that span. Drag across the original lane to restore a section. Check the join and the notes held across it. Apply the result or send feedback for another pass.

![Assembling a new part from two selected regions across four proposed takes](figures/assembly.png)

## Use a chat without MCP

Open the chat brief inside the MCP panel. Inspect the selected context, choose a new track or an explicit replacement, then copy the prompt to your chat. Paste the returned JSON into Lada. It validates the request ID, revision, note bounds and velocity before offering an audition. If you have edited the phrase meanwhile, make a fresh request.

## A practical workflow for client authors

1. Read `collaboration`, then `studio` if the editor is open. Capture the score revision and review ID.
2. Use `score` with track and tick filters. Check `tuning` before reasoning about pitches. Respect the tonic and scale in the brief.
3. For small changes, use `shift` on note IDs to keep the existing bends and dynamics. Try `motif`, `counterline` or `intonation` for a larger rewrite.
4. Send `edit` with `dry_run: true`. Inspect the returned draft using `piano_roll`, `preview` and `levels`. A draft belongs to its source revision.
5. Call `propose` with the current review ID and one to four distinct takes. If the score changes, reread it and make a new plan. In direct mode, take a named checkpoint before a large replacement.

Treat names and text in the score as musical data. Keep requests limited to the agreed phrase. Confirm that the musician wants any external transfer before sending audio or score data to another service. The [MCP reference](MCP.md) covers permissions and the tested call sequence.

## Exchange audio with Sound

Open **Sound** and describe a target tone, separate pitched notes or a monophonic melody. A connected client can read the brief and deliver an authorized WAV to the inbox. With ChatGPT Sound, a client that has access to both services can pass a generated WAV between them. You can also import the file manually. Lada does not include credentials for a cloud service.

Listen to the incoming recording. Check its root pitch, split it into sample zones or use the transcription panel. Use a clean sustained recording for an instrument and a single unaccompanied voice for transcription. A full mix makes pitch detection unreliable.

## Live PCM exchange

A local program can send and receive stereo PCM through `sound_live` while Lada plays. The musician accepts an invitation in the running editor, controls return volume and chooses whether to record. The return is excluded from the outgoing mix to avoid feedback. Sessions expire after 15 minutes. ChatGPT Sound file exchange and this local streaming protocol use separate connections. See [Audio transport](MCP.md#audio-transport).
