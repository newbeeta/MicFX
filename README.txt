MicFX  |  Windows 10/11 x64
ENGLISH
=======

MicFX Freeware License v1.0 | Copyright © 2026 MicFX
Free for personal and professional use, including monetized content.
See LICENSE for the full terms and NOTICE.txt for third-party notices.

Use MicFX to process your microphone, record WAV files and send your voice
to other apps. For recording or headphone monitoring alone, skip VB-CABLE.

1. Install MicFX
----------------
Close any running copy with Settings > Exit MicFX. Back up your presets
before testing. MicFX uses egui and OpenGL.

The default virtual microphone output uses VB-CABLE by VB-Audio.
  Run MicFX-Installer.exe. For a virtual microphone, select
  "Virtual Microphone Driver - VB-CABLE by VB-Audio" under Components.
  Skip this option if the standard VB-CABLE is already installed.
  Approve the administrator prompt for VB-Audio, choose Install Driver
  and restart Windows after installation. If offered Remove Driver, cancel
  and check the existing cable first. Removing MicFX leaves VB-CABLE installed.

2. Connect your microphone
--------------------------
  • In Windows, keep your usual speakers or Bluetooth speaker as playback
    output. Set the physical microphone as the communications input.
    Allow desktop apps to access the microphone.
  • In MicFX, use the lower-left selector to choose the physical microphone,
    for example your 3.5 mm headset mic. Leave Monitor off for now.
  • Open Settings > Audio Devices. Select Output Device > CABLE Input
    and turn on Virtual Mic. For Voicemeeter or Virtual Audio Cable,
    choose its virtual input instead and use its matching recording device.
    MicFX remembers the selection and pauses transmission on disconnect.
  • For VB-CABLE, select CABLE Output as the microphone in Discord, Zoom or your game.
    In OBS, add an Audio Input Capture source and select CABLE Output.
    Keep headphones or speakers selected for playback in the receiving app.

Why the names look reversed
  CABLE Input receives audio from MicFX. CABLE Output delivers that audio
  to the receiving app. Any other program playing into CABLE Input can
  also be heard there. Never use it as the Windows default speaker.

Optional display name — Microphone (MicFX)
  Press Win + R, enter mmsys.cpl and press Enter. On the Recording tab,
  open CABLE Output > Properties > General. Replace the name at the top
  with Microphone (MicFX) and click OK. Leave CABLE Input unchanged.
  Reopen your voice app and reselect the renamed microphone. Some apps
  also show the VB-Audio device name. The change applies across Windows.
  To undo it, enter CABLE Output in the same field.

3. Check your sound
-------------------
  Select Neutral, speak and watch the input meter in the receiving app.
  Switch to Deep Clear Voice and compare with FX Power on and off.
  Mute MicFX. If your voice still comes through, check for a second
  physical mic source in the receiving app. Unmute before going live.

  FX Power on   Processed microphone
  FX Power off  Original microphone, with recording and monitoring available
  Mute          Silence from MicFX while the recording timer keeps running
  Monitor       Listen on headphones chosen in Settings > Audio Devices
  Record        Click once to start and again to stop a stereo WAV

  Start monitoring at low volume. Use headphones to avoid feedback.
  Choose the WAV format, sample rate (default 48 kHz) and folder in Settings > Recording.
  The default folder is Documents\MicFX\Recordings.

  In Settings > Performance, choose Custom under Buffer Mode. Drag the
  slider or click the number, type 128–4096 samples and press Enter.
  Switching to a preset keeps the last custom size.

4. Presets, effects and calibration
----------------------------------
  Click the preset name. Under My Presets, the three buttons share one row.
  + Save New    Save current settings as a personal preset.
  Export        Write the current settings, including unsaved edits, to
                a .micfx file. This does not overwrite the saved preset.
  Import        Open a .micfx file smaller than 128 KiB and name the copy.

  When switching with unsaved changes, Cancel keeps editing and Discard
  switches presets. Save As creates a personal copy of a factory preset.
  Save updates an existing personal preset before switching.

  A star marks edits. The save icon updates the selected personal preset.
  The pencil renames it and the trash icon deletes it. Factory presets
  stay unchanged. Remember Last Preset restores the last session and
  keeps unsaved edits marked with a star.

  Only one EQ mode runs at a time. Start with Vocal EQ. In Parametric,
  double-click empty space to add a band, drag to adjust frequency and
  gain, scroll to change Q and right-click a point to remove it.
  Click an effect panel heading to bypass that panel. Hold ] while MicFX
  has focus to compare, then release. Ctrl + Alt + M toggles mute,
  Ctrl + Alt + N toggles FX Power and Ctrl + Alt + B toggles Monitor.
  These three global shortcuts also work in the system tray. Change them
  in Settings > Shortcuts & Alerts. Enable Shortcut Notifications there
  for Windows alerts (off by default). Mute Notifications silences them.
  Hover over the tray icon for status. Right-click to switch presets,
  toggle effects, mute or monitoring, open Settings or exit.
  Blue means effects on, gray means off, orange means no mic, red means
  muted. A red dot indicates recording.
  Waveform is the default. Click it to choose another visualizer.

  Use Settings > Help > Check for Updates, then Download Update.
  Stop recording and choose Exit & Install to start the installer.
  Only newer versions are offered. You can skip VB-CABLE if installed.

  For Smart Calibration, stop recording, turn Monitor off, enable FX,
  unmute and restore bypassed panels. Choose a profile and press Start
  Calibration. Stay quiet for 5 seconds, speak normally for 10 seconds,
  then more loudly for 5 seconds. Compare Original and Enhanced using
  headphones. Choose Apply Settings or Save as Preset.

5. Troubleshooting
------------------
  Driver unavailable    Restart Windows after installing the standard
                        VB-CABLE. Check for CABLE Input on Playback and
                        CABLE Output on Recording in mmsys.cpl. Enable
                        both. Keep the playback name CABLE Input.
  No voice              Check the physical mic, Virtual Mic, mute and the
                        receiving app's input. Keep MicFX running.
  Echo or double voice  Turn off Monitor and duplicate input sources.
  Music gets quieter    In mmsys.cpl > Communications, try Do nothing.
                        Check your voice app's attenuation settings too.
  Shortcut conflict     Free the shortcut and click Retry, or change it.

By default X hides MicFX in the tray. Exit MicFX in Settings or the tray stops the
audio stream. MicFX mute affects only audio sent by MicFX.
Session backup — %LOCALAPPDATA%\MicFX\state.json
Completely exit MicFX before copying session files.

VB-CABLE by VB-Audio • https://www.vb-cable.com/
VB-CABLE is a donationware, all participations are welcome.
Licensing and support • https://vb-audio.com/Services/licensing.htm

Performance and routing
----------------------------
Settings > Performance > Low Latency requests a short audio period when
supported. The estimate includes buffers and DSP, not external app delays.
AI Quality adds 20 ms. Use Balanced if you hear dropouts.
With FX enabled, a stereo peak guard limits the processed signal to -1 dBFS.
Lower hardware gain if your microphone already clips before processing.
Check Settings > Audio Devices for routing status. Reconnect the selected
device after a dropout. Restart recording or calibration if interrupted.

Recording Recovery
------------------
MicFX checks the current recording folder at startup. To recheck a folder,
select it in Settings > Recording and click Check now. Keep the matching
.micfx-pending file with an interrupted recording. A recovered copy ends
in .recovered.wav. The original stays untouched. Only complete frames that
reached disk can be recovered. Recording does not resume automatically.

Gaming audio
------------
Enable Restoration > Noise Control and choose Noise Reduction, AI Gaming
or AI Quality. Save the preset to retain your selection. Set Ultra Low Latency
separately in Settings > Performance. AI Gaming uses the previous RNNoise
analysis to control three frequency bands in the live signal. Sudden
noises can pass through. AI Quality uses the denoised audio directly.
Ultra Low requests the shortest supported period and replaces limiter
lookahead with sample peak limiting. Choose Low Latency if sound breaks up.
The estimate excludes VB-CABLE's internal buffering and receiving apps.
