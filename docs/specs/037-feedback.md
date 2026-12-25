---
status: done
---

# Feedback

While using the app the user writes down a bug or an idea with one tap, with a picture of the screen they can draw on, and later hands all of it over as one file.

## Behaviour

- Settings has a Feedback group with a switch, off by default. While it is on, every screen's header has a Feedback button, last on the right.
- The tap takes a picture of the app's own window, without any permission. Then a sheet asks for the kind (Bug, Idea, Other), the words and whether to include the picture, which it does at first.
- "Mark up the picture" opens it full screen: a finger draws in one ink, with Undo, Clear, Cancel and Done.
- Back or a tap outside hides the sheet and keeps what was entered. Cancel and Save clear it. The next tap takes a new picture.
- A report keeps the kind, the words, the screen, the last 50 steps (screens opened, what kind of thing was written, app shown or hidden), the app and Android version, the device, the screen and font size, the time, the picture as taken and the marked one.
- Steps never hold a value, a name or anything typed. A key never shows in a picture. There is no copy of the data.
- Reports stay in the app's private storage, apart from the data: not in an export, and an import leaves them. Nothing is sent anywhere.
- Settings, Feedback, Reports lists them, newest first, with picture, time, kind, screen and the start of the words. A report's page changes its words and marks, and deletes it after a confirmation. Damaged ones are only counted.
- "Save all" writes one zip through the file picker: `reports.json` and the pictures. "Delete all" asks first and takes the damaged ones too. Both work with the switch off too.
- `just fetch-reports` unzips every such file in the Download folder of the connected phone into its own folder under `reports/`, which git ignores, and then deletes it on the phone without asking. A file that fails stays there, and the recipe says so. Only the user runs it.

## Acceptance

- [x] From any tab a report with a marked picture takes the button, a kind, words, "Mark up", a stroke, Done and Save.
- [x] Marks sit where they were drawn, also after a rotation and when changed later.
- [x] A half-written report survives hiding the sheet and rotation; saved ones survive a restart, an export and an import.
- [x] The zip opens on a computer and holds every report with both pictures; no step in it names a value or a habit.
- [x] Usable at 320 dp, at 360 dp with a font of 200 %, and with TalkBack labels.

## Out of scope

- A copy of the data in a report, sending reports anywhere, and pictures of sheets and dialogs.

## Design

- Derived. The ink is one colour used for nothing else.
