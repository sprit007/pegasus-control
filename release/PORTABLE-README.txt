PEGASUS CONTROL — Windows x64 portable
====================================

Independent mouse configuration utility for Kreo Pegasus.

GET STARTED

Extract the complete ZIP into a folder you own, such as Documents\PegasusControl.
Run pegasus-control-modern.exe. Do not run pegasus-control-tray.exe manually.
Keep the two executable files together and retain their original filenames.

There is no installer, service, registry startup entry, or Rust toolchain
required to use the packaged application. Windows 10 (recent releases) or
Windows 11 x64 is intended; the tested target is Windows 11.

The first launch starts with local default settings if no saved profile exists.
The settings displayed by the editor are not a complete hardware readback.
The mouse is not configured simply by launching the application. Use the
application's Apply changes command only for the settings you intend to write.

BACKGROUND MODE

Enable Run in background on Performance to make the X button close to the
lightweight notification-area host. Regular Minimize remains on the taskbar.
A click opens the application again. Right-click the tray icon and choose
Exit completely to stop the background process.

SETTINGS & MOVING TO ANOTHER FOLDER

The portable application keeps its profiles and preferences in the writable
folder beside its executable, not in a system-wide installation:
  PegasusControl.modern.profiles.txt
  PegasusControl.modern.preferences.txt

An optional older PegasusControl.modern.draft.txt can be migrated by the app.
Unapplied edits handed off to the native tray may temporarily be preserved in
PegasusControl.modern.tray-recovery.bin. Reopen the app and resolve these edits
before moving or deleting a folder. Diagnostic apply logs may also be created
locally when settings are applied.

To migrate an existing profile, exit all Pegasus processes first, then copy
the existing profile and preferences files from the current application folder
into the new portable folder. Back up any destination files before replacing
them. Do not copy a transient recovery journal from another session.

To remove the application, exit completely, then delete its portable folder
after backing up any settings you want to keep.

LICENSE AND SOURCE

This is an independent utility, not an official Kreo product.
Pegasus Control is licensed under GNU General Public License version 3 only
(GPL-3.0-only). See LICENSE.txt and COPYRIGHT.txt. It is provided without
warranty under the terms in LICENSE.txt.

THIRD-PARTY contains upstream notices, including exact-version recovered
notices. Third-party components retain their applicable license terms.
SOURCE.txt identifies the corresponding-source requirements for this build.

This is a private release candidate; do not distribute it publicly until
the matching Corresponding Source and release notices are available
alongside the binary package. The executables are not code-signed.
