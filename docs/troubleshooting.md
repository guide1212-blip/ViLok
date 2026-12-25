# Troubleshooting ViLok

Every error below uses real messages from the current ViLok preview. You never need administrator privileges or disabled OS security to fix these issues.

---

### 1. Executable not found (`vilok.exe` or `vilok` not recognized)
- **What happened:** Your terminal says `'vilok' is not recognized` or `Try-ViLok.cmd` prints `ViLok could not find vilok.exe next to this launcher.`
- **Why:** PowerShell does not run programs from the current folder without `.\`, or ViLok is not in your system `PATH`.
- **Fix:** Inside the extracted `ViLok\` folder, type `.\vilok.exe demo` (PowerShell) or `./vilok demo` (macOS/Linux). If using `Try-ViLok.cmd`, make sure `vilok.exe` is in the same folder.

### 2. Incorrect file extension (`.vilok.txt`)
- **What happened:** `Choose a program file ending in .vilok.`
- **Why:** Notepad and some text editors silently append `.txt` when saving (creating `hello.vilok.txt`).
- **Fix:** In Notepad, choose **Save as type: All Files (\*.\*)** before saving as `hello.vilok`. In Windows File Explorer, enable **View → Show → File name extensions** and rename `hello.vilok.txt` to `hello.vilok`.

### 3. Wrong working directory
- **What happened:** `Could not find a program at 'hello.vilok'. Check the file name and folder.`
- **Why:** Your terminal is open in a different folder than the one containing your `.vilok` file.
- **Fix:** Check the path shown in your terminal prompt. Either `cd` into the folder containing `hello.vilok`, or pass the full path in quotes (for example `.\vilok.exe run "C:\My Scripts\hello.vilok"`).

### 4. ZIP not extracted
- **What happened:** Double-clicking `Try-ViLok.cmd` inside a ZIP preview window fails, or `vilok.exe` cannot find `examples\`.
- **Why:** Windows File Explorer lets you preview inside a `.zip` without actually extracting the files next to each other.
- **Fix:** Right-click the `.zip` file, choose **Extract All...**, open the extracted `ViLok\` folder, and run `Try-ViLok.cmd` from there.

### 5. Missing syntax highlighting in VS Code / Antigravity / Cursor
- **What happened:** `.vilok` files appear as plain white/black text.
- **Why:** The optional `editors/vscode` extension is not installed or loaded, or the file extension is `.vilok.txt`.
- **Fix:** Verify the file ends in `.vilok`. Then follow [editors/vscode/README.md](../editors/vscode/README.md) to copy the extension into your editor's extensions folder (or launch with `--extensionDevelopmentPath=./editors/vscode`) and restart the editor.

### 6. Smart / curly quotes
- **What happened:** `Line 1: Use straight double quotes, like "Hello". Replace the curly quotes around the text. No steps ran.`
- **Why:** Word processors, messaging apps, or AI web chats often replace `"` with `“` or `”`.
- **Fix:** Replace the curly quotes around text values with straight double quotes (`"`). Curly quotes *inside* an already-quoted string are fine.

### 7. Invalid number input
- **What happened:** When answering `ask for a number as ...`, ViLok prints `Enter a whole number, like 5 or -3.` and asks again instead of continuing.
- **Why:** ViLok expects a whole number between `-9223372036854775808` and `9223372036854775807` (no letters or decimals).
- **Fix:** Type a whole number (for example `15`, `0` or `-3`) and press Enter.

### 8. Undefined variables
- **What happened:** `Line 2: 'total' might have no value here. Set it first on every path, or write "total" for text. No steps ran.`
- **Why:** You used a variable name before setting it with `set` or `ask`, misspelled it, or set it on only one branch of an `if`/`otherwise` block.
- **Fix:** Set the value before using it (and on both `if` and `otherwise` branches if needed after `end if`). If you meant to show the literal word, wrap it in straight double quotes (`"total"`).

### 9. Unclosed blocks
- **What happened:**
  - `Line 1: Close this 'if' with 'end if' on its own line. No steps ran.`
  - `Line 1: Close this 'repeat' with 'end repeat' on its own line. No steps ran.`
  - `Line 4: Write 'end if' or 'end repeat'. No steps ran.`
- **Why:** Every `if` needs a matching `end if`, and every `repeat` needs a matching `end repeat`.
- **Fix:** Add the missing closing line (`end if` or `end repeat`) in the right order.

### 10. Incorrect text encoding
- **What happened:** `Could not read 'hello.vilok'. Check that you can open it and that it is saved as UTF-8 text.`
- **Why:** The file was saved in a non-UTF-8 encoding (such as UTF-16 or ANSI with special characters) or cannot be opened due to file permissions.
- **Fix:** Open the file in Notepad or VS Code and re-save it as **UTF-8**.
