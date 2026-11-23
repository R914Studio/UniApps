# UNITV iPad test (Swift Playgrounds)

A tiny iPad app that checks two things before we build the real one:

1. It can log in to your IPTV provider.
2. It can download the live channel list.

It shows a short log ("What happened") and the channel list with a search box.
Your server, username and password are typed on the iPad each time you run
it; the test saves nothing (saving inside Swift Playgrounds failed with a
"CurrentUser.txt" permission error).

The only code file is `ContentView.swift`, in this folder.

## 1. Get the code onto the iPad

Use one of these:

- **From GitHub (easiest):** on the iPad, open Safari and sign in to github.com.
  Open the repo **R914Studio/UNITV**, then the folder
  **iPad-Test-Swift-Playgrounds**, then **ContentView.swift**. Tap **Raw**
  (top right of the code), then press and hold the text, tap **Select All**,
  then **Copy**.
- **Without GitHub:** on the PC, open
  `D:\Projects\UniApps\apps\UniTV\iPad-App\Swift-Playgrounds-Test\ContentView.swift`
  in Notepad, press Ctrl+A then Ctrl+C, and send it to yourself (email,
  WhatsApp, Notes…). On the iPad, open it and copy all of the text.

## 2. Make the app in Swift Playgrounds

1. Install **Swift Playgrounds** from the App Store (free, made by Apple).
2. Open it and tap **App** (the "+ App" / "New App" tile) to make a new app.
   Rename it **UNITV Test** if you like (press and hold its name).
3. Open the new app. In the left sidebar you'll see two files:
   **MyApp** and **ContentView**. Tap **ContentView**.
   (No sidebar? Tap the sidebar button at the top left.)
4. Tap inside the code, press and hold, tap **Select All**, then delete it.
5. Press and hold in the empty editor and tap **Paste**.
   Leave **MyApp** as it is.

## 3. Run it

1. Tap **Run** (the ▶ button above the preview on the right). The app
   appears in the preview. The button with two arrows makes it full screen.
2. Type your server address, username and password
   (the same ones as in UNITV on Windows: Settings).
3. Tap **Log in and load channels**. It takes a few seconds.

## 4. Tell Claude what happened

Take a screenshot of the **What happened** section and send it, or press and
hold a line to copy it.

- ✅ lines: that step worked. If you see "… live channels", the test passed.
- ❌ line: send that line exactly as shown.
  - **"error -1022" / App Transport Security** means iPadOS blocked the
    plain `http` connection your provider uses. That's the one thing this
    test is really checking; tell Claude and we'll look at the workaround.
- If Swift Playgrounds shows red errors in the code instead of running,
  screenshot those.
