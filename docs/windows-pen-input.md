# Windows pen input verification

[Navigation and tablet setup](guide/navigation.md) · [Application integration](architecture/integration.md)

## Trace a pen contact

Start in `src/tablet/windows.rs` for classification and `src/tablet/pen.rs`
for routing. SketchOtter observes the native pointer frame before winit 0.30 converts both
`PT_PEN` and `PT_TOUCH` into `Touch`. The message hook returns false so winit
still handles dispatch, capture, coordinate conversion and coalesced history.
Native metadata stays queued until its matching egui touch event is consumed:
eframe can repaint between individual contacts from the same native frame.
The raw-input adapter removes pen contacts from touch gestures, reads pressure
only from those pen contacts, and synthesizes a pen-owned primary pointer.
Once a native down identifies a pen, its contact keeps that identity through
move, release and cancellation even if a later event lacks matching metadata.
This prevents a missed release from leaving UI buttons held instead of clicked.
It suppresses emulated finger/mouse pointer events during pen input and retains
suppression for existing fingers until they lift. A takeover clears any camera
gesture already in progress. No pressure threshold is used to identify a pen.

## Run the focused checks

From the repository root, run the same filters used by Windows packaging CI
on pull requests that trigger the Native packages workflow.

```sh
cargo test --locked --lib tablet::
cargo test --locked --lib native_pen_
```

The first checks contact classification and routing. Windows-specific tests
need Windows. The second exercises pen takeover after a finger contact and
brush selection after sculpting. Check that the test output lists the
expected tests before relying on the result.

## Check a Windows touchscreen with an active pen

1. Enable touch gestures and use the default one-finger orbit mapping. Drag a
   finger to rotate, then two fingers to pan/pinch. Lift all contacts.
2. Hover the pen: the brush cursor follows without sculpting. Press and drag:
   clay changes while the camera remains still. Lift and repeat several times.
3. Enable brush strength pressure and compare light and firm strokes. Confirm
   the live pressure changes; a finger must not supply brush pressure.
4. Rest a finger first, then start a pen stroke. The pen must own the stroke
   position; moving or lifting that finger must not move the camera, change
   pressure, end the pen stroke or trigger undo/redo.
5. Repeat with a palm/finger added after the pen. After lifting the pen, existing
   fingers remain ignored until lifted; a fresh finger gesture works normally.
6. Test a quick tap, drag outside the client area, canceled contact, and switching
   away from the app mid-stroke. Return and confirm no stuck stroke or gesture.
7. Repeat pen sculpting with touch gestures disabled. Check mouse controls and
   ordinary UI buttons after all pen/finger contacts have ended.
8. Use the pen to select several different brushes, both before and after
   sculpting. Try quick taps and slower taps, then adjust brush size with the
   pen. Confirm each brush highlights on release and the next stroke uses it.
   Repeat with a finger resting on the drawing area, then lift all contacts and
   confirm finger and mouse selection still work.

Physical-device verification is required in addition to passing CI; synthetic
input cannot establish what a particular driver delivers.

If a device still rotates with the pen, open **Tablet & navigation**, make a
short pen stroke, and capture the Windows input status. It reports native and
routed pen/finger counts, unclassified contacts, pending/discarded metadata, and
native API failures with the last Win32 error. Native pen counts without routed
pen counts indicate a matching problem; zero native pen counts help distinguish
a missing native message from a driver that reports touch instead of pen.
