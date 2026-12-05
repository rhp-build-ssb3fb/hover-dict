What's new in this version

Screen reading (the important part):
- The capture area is much wider and taller, so the pointer no longer has to sit inside the word.
- Five passes are tried in order and the first one that finds a word wins: normal contrast, inverted for dark pages, a wider region, the wider region inverted, then a 4x adaptive black and white pass for tiny or low contrast text.
- The popup card is excluded from the capture, so the app can no longer read its own text instead of the page.
- If the first grab reads nothing, it quietly tries once more 160 ms later, which covers a repaint, a scroll or a video frame.
- The word is the nearest one to the pointer with distance measured mostly along the line, so a slightly off hover still reads the right word.
- Punctuation, quote marks and Arabic diacritics are trimmed, so "word," reads as "word" and a vowelled Arabic word matches its dictionary entry.
- Coming back to the same spot within 2 seconds reuses the last read, so it is instant.

New in this version:
1. Ctrl+Alt+D reads the word under the pointer immediately, without waiting for the hover delay.
2. Diagnostics window in the tray menu: which screen reading languages Windows has installed, dictionary and saved word counts, the last word and line read, a Test capture button, a Copy report button, and the error log.
3. An error log at %APPDATA%\HoverDict\error.log, so a failure can be reported instead of guessed at.
4. The capture area is drawn for half a second when nothing is read, so it is visible what the app was looking at. Toggle in the diagnostics window.
5. Pause hover for 10 minutes, 30 minutes or an hour from the tray menu, with a resume item and the state in the tray tooltip.
6. Copy word and copy definition buttons in the popup header, and Ctrl+C copies the word while the popup is open.
7. Export saved words to CSV (word, state, definition, language, date) for Anki or a spreadsheet, and import a plain word list.
8. Clear the lookup history from the tray menu.
9. A Follow Windows theme option, so the popup and the main window match the Windows light or dark setting.
10. The main window remembers its size and position.
11. The tray tooltip shows the version, the hover state and the dictionary entry count.

Installer:
- HoverDict-Setup-vX.exe is a normal Windows installer: it installs the small build for the current user, adds a Start menu entry and an optional desktop shortcut, and it checks for the .NET 8 Desktop Runtime and offers the Microsoft download page if it is missing.
- The portable exes are still published as before. The full one needs nothing installed.
