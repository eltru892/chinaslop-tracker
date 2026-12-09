## What's new in v1.1.1

- **Saved appearance survives demo-mode restarts.** The palette, background image, overlay, and custom color are kept in a separate demo preferences file.
- **Background-derived palettes are closer to the web tracker.** The native app uses the web app's dominant-color sampling rules.
- **Windows layout improvements.** Daily and Weekly cards have clearer progress bars, the Events timeline keeps its date header visible, and History adapts to narrower windows.
- **Desktop polish.** Updated window controls, dialogs, background gallery, and app icon.

## Download and run

Download the **Windows x64 ZIP**, extract the entire folder, and open **Chinaslop Tracker.exe**. Keep the **assets** folder beside the executable. `SHA256SUMS.txt` contains the archive checksum.

This portable, unsigned build runs on Windows x64. Windows may show an unknown publisher warning. The native app stores its settings and history in your Windows user profile.

Validation includes automated tests on Windows and a startup smoke test of the packaged app with synthetic data.

This release contains the native Windows app.
