# UniSafe: Specification (v1, Windows)

Status: **first version built** (2026-11-23). All points decided in the Q&A of 2026-11-23, with these later changes: UniSafe has **one safe with two sections**, set up **during installation**; opening UniSafe asks for the password immediately; the background is very dark green.

## 1. What it is

UniSafe is a protected folder. When it starts it asks for a password; the right password opens an Explorer-style window with the files kept in the safe. The files are stored encrypted and are only decrypted while you use them.

- **Two safes, two passwords.** Password 1 opens safe 1, password 2 opens safe 2. Each looks like the only safe; nothing shows that the other exists.
- **Wipe password.** A third password shows "Working…" with an hourglass while it destroys the contents of both safes, then opens an empty safe as if nothing happened.
- **Windows only** for now (`Windows-App/`), **English only**, UniApps design language (dark green, gold), logo **A · Padlock**.

## 2. Setup (during installation)

UniSafe has **one safe** with **two sections** (safe 1 and safe 2). It is set up once, at the end of installing; the app itself never offers to create a safe.

1. **Create the safe, or use an existing safe file.** The installer runs UniSafe's setup, which offers **Create the safe** or **Use an existing safe file** (after reinstalling with the safe kept). If a safe is already set up, setup is skipped. Using an existing file skips steps 3–5.
2. **Choose where the safe lives.** You must pick a folder or drive (a USB stick works). No default is offered. UniSafe remembers it and opens that safe directly from then on.
3. **Choose the size of each section** (e.g. section 1: 40 GB, section 2: 10 GB). Both live in one fixed-size safe file, so nobody can tell how full it is or whether a second safe is inside. Each safe can be **enlarged later** in Settings (the one that's open), never shrunk.
4. **Create all three passwords:** safe 1, safe 2 and the wipe password. Each is typed twice; the three must differ. **No password rules** (any length).
5. **No recovery.** UniSafe explains clearly: a forgotten password means those files are lost for good. You confirm you understand.

## 3. Opening and locking

- **Opening UniSafe asks for the password immediately**: no other screen first. (If no safe is set up, it says to run the installer again. If the safe file has moved or is on a drive that isn't connected, it can look for it.)
- **Wrong passwords:** after 3 wrong tries in a row, the next try waits 5 s, then 30 s, then 5 min (and stays at 5 min). Nothing is ever deleted because of wrong tries.
- **Right password:** the safe opens in UniSafe's window and as a **virtual drive** (e.g. `S:`), see §5.
- **Locking happens when the UniSafe window is closed.** If files from the safe are still open in other programs, it warns first: "2 files are still open in other programs. Save and close them first." with **Lock anyway** / **Cancel**.
- Locking removes the drive, clears keys and thumbnails from memory, and returns to the password screen (or quits).
- Which safe is open is never shown (no "Safe 1/2" label, same look and title for both).

## 4. The safe window (Explorer-style)

- Folders inside the safe: create, rename, move, delete.
- Thumbnails for pictures and videos, made inside UniSafe and **kept in memory only**.
- **Add files:** drag in from Explorer, an Add button, or paste. After adding, UniSafe asks **"Delete the originals?"** (Keep / Delete); Delete securely deletes them (§7).
- **Cut / copy / paste in and out:**
  - Copy in Explorer → paste in UniSafe: originals kept.
  - Cut in Explorer → paste in UniSafe: **moved**, originals securely deleted (no question).
  - Copy / cut in UniSafe → paste in Explorer or the desktop: decrypted copies are written there (cut also removes them from the safe).
- **Export:** copy files or folders back out to a normal folder.
- **Open:** double-click opens the file in its usual program, straight from the virtual drive.
- Rename, delete (inside the safe), sort, list / thumbnail views.

## 5. Virtual drive

While a safe is open it also appears as a drive letter (first free one from `S:` onward) in Explorer and in **every program's Open and Save dialogs**:

- **Open** files from the safe in any program; they are decrypted in memory only, never written to disk in plain form.
- **Save into the safe** from any program (Word's Save As, browser downloads…); data is encrypted as it's written.
- **Edits are saved back** into the safe automatically, because the program is writing to the safe itself.
- Needs the free **WinFsp** driver (installed once with admin rights; the UniSafe installer will include it).

## 6. The wipe password

1. Shows **"Working…"** with an hourglass.
2. Destroys the keys of **both safes** first (instant: without the keys the data can no longer be decrypted), then overwrites their data with random bytes.
3. Sets up both safes again, empty, under the same passwords.
4. Ends by opening an **empty safe**.

From then on all three passwords keep working: passwords 1 and 2 open their (empty) safes, the wipe password keeps showing an empty safe. Nothing tells that a wipe happened.

## 7. Secure deletion

Whenever UniSafe deletes a file **outside the safe** (originals you moved in, files you cut, anything it wrote itself), it:

1. turns off NTFS compression if the file uses it (otherwise the overwrite could land elsewhere on the disk),
2. overwrites the file's hidden extra parts (NTFS alternate data streams, e.g. the "downloaded from" note Windows adds) and then the whole file with random data, forcing each to disk,
3. shrinks it to 0 bytes, sets its dates to 1 January 1980 and renames it to a random name, so its size, dates and name don't linger in the disk's index,
4. deletes it. Folders are emptied this way, renamed to a random name and removed.

One pass of random data is the method: on today's hard disks a single overwrite can't be recovered (NIST SP 800-88), so more passes only add time.

Inside the safe, deleted files' space is overwritten with random data, so nothing is left in the safe file either.

**Honest limits** (shown once in Help):

- **SSDs and USB flash** move data around internally, so overwriting can't guarantee old copies are gone. Using BitLocker (full-disk encryption) as well covers this.
- **Copies Windows keeps elsewhere**: shadow copies / System Restore, File History or other backups, OneDrive or other cloud sync (and its own recycle bin) may still hold a version of the original.
- **Other programs keep their own copies**: Word's autosave and recent-files list, Windows' thumbnail cache if you browse `S:` in Explorer, browser caches… UniSafe can't wipe those. Using UniSafe's own window for browsing pictures avoids the thumbnail cache.

## 8. Security design

- **Keys from passwords:** Argon2id, set strong: **about 1 GB of memory and 2–3 seconds per password check** on a normal PC (memory-hard, so guessing passwords stays slow and expensive even on cracking hardware). Unlocking takes a couple of seconds and shows "Unlocking…"; every password is checked against all three key slots with the same work, so the time never reveals which password was entered.
- **No cascade:** one cipher (below) is enough; stacking a second cipher was considered and left out.
- **Encryption:** XChaCha20-Poly1305 with 256-bit keys: everything in the safe file is encrypted and authenticated (tampering is detected), including file names, folder structure and sizes.
- **Libraries:** the audited, open-source RustCrypto crates (`argon2`, `chacha20poly1305`); no home-made cryptography.
- **Safe file layout:** one fixed-size file filled with random data. It holds three key slots (one per password) and two data areas, all indistinguishable from random. A safe with one password unlocked only ever touches its own area, so safe 1 can never overwrite safe 2.
- **Sizes:** each safe's size is set at setup (§2); the safe file's size is their sum plus the key slots. Enlarging one safe grows the file; the file never reveals how it is split.
- Rust for the whole app, like UniTV and UniDown; WinFsp for the drive.

## 9. Look

- UniApps design language: dark green surfaces, gold for what's active, ivory text (see `docs/design-language.md` at the top of UniApps), with a **very dark green background** (`#06120E`).
- Logo **A · Padlock**: a gold padlock whose shackle is the golden U (like UniView's), with a keyhole in the lock body, on the dark-green tile; "Uni" gold, "Safe" ivory.

## 10. Installer and uninstall

- An installer like UniTV's and UniDown's (Start Menu shortcut, desktop shortcut checkbox). It installs for **all users and needs admin rights**, because it also installs the **WinFsp** driver if it's missing; it then runs the safe's setup (§2).
- **WinFsp licence:** free for personal use and for open-source software. Distributing UniSafe as closed-source software needs a commercial licence from WinFsp's author.
- **Uninstall asks whether to delete the safe permanently:** "Also permanently delete your safe? Every file in both safes will be destroyed and can't be recovered." **No** is the default.
  - **No:** the safe file stays where it is; reinstalling UniSafe and pointing it at that file opens it again.
  - **Yes:** UniSafe destroys the key slots first, then overwrites the whole safe file with random data and deletes it (as in §7), and removes its settings. If the safe is on a drive that isn't connected (e.g. a USB stick), it says so and removes only the settings.
- Uninstalling never touches files you exported or copied out of the safe.

## 11. Later (not in v1)

- Other platforms.
