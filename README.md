# setupcheck

setupcheck gets your computer ready to work on an open-source app written in Rust,
such as the Craft apps. It finds what is missing and makes one script that installs it.

This is an early test version (0.01 alpha). It may have mistakes.

**Go to the part for your computer. You only need to read that part.**

- [Windows](#windows)
- [Mac](#mac)
- [Linux](#linux)

---

## Windows

1. Click this link to download the file: **[setupcheck-windows.zip](https://github.com/nicksoph2/setupcheck/releases/download/v0.01-alpha/setupcheck-windows.zip)**
2. Open your **Downloads** folder.
3. Right-click **setupcheck-windows.zip**. Click **Extract All**, then click **Extract**. A new folder opens.
4. In that folder, double-click **setupcheck**.
5. A blue box says "Windows protected your PC". Click **More info**, then click **Run anyway**.
6. A black window opens and shows a numbered list of apps. Type the number of your app and press **Enter**.
7. It asks which folder the app's code should go in. Press **Enter** to use the folder it suggests. To pick a different folder, type **b** and press **Enter**, then choose the folder in the window that opens.
8. It lists what it will do to get your computer ready. Press **Enter** and it does it for you. It may ask for your password, and it asks you to sign in to GitHub.
9. When it finishes, a page opens in your web browser and shows the result.

The blue box in step 5 appears because setupcheck is new and has not been signed with
Microsoft. Only click Run anyway for a file you downloaded from this page.

---

## Mac

1. Click this link to download the file: **[setupcheck-mac.zip](https://github.com/nicksoph2/setupcheck/releases/download/v0.01-alpha/setupcheck-mac.zip)**
2. Open your **Downloads** folder. If you see the zip file and no folder with the same name, double-click the zip file. Open the folder.
3. Double-click **setupcheck**. The Mac says it cannot open it. Click **Done**.
4. Click the Apple menu, then **System Settings**, then **Privacy & Security**. Scroll down to the line about "setupcheck" and click **Open Anyway**. Type your Mac password if it asks.
5. Double-click **setupcheck** again. Click **Open Anyway**.
6. A window opens and shows a numbered list of apps. Type the number of your app and press **Return**.
7. It asks which folder the app's code should go in. Press **Return** to use the folder it suggests. To pick a different folder, type **b** and press **Return**, then choose the folder in the window that opens.
8. It lists what it will do to get your computer ready. Press **Return** and it does it for you. It may ask for your password, and it asks you to sign in to GitHub.
9. When it finishes, a page opens in your web browser and shows the result.

Steps 3 to 5 are needed once, because setupcheck is new and has not been signed with
Apple. Only click Open Anyway for a file you downloaded from this page.

---

## Linux

There are two ways. Use whichever you find easier.

### Using the GUI

1. Click this link to download the file: **[setupcheck-linux.zip](https://github.com/nicksoph2/setupcheck/releases/download/v0.01-alpha/setupcheck-linux.zip)**
2. Open your **Downloads** folder in the Files app.
3. Right-click the zip file and click **Extract** (it may say **Extract Here**). Open the new folder.
4. Right-click an empty part of that folder's window and click **Open in Terminal**. A terminal window opens.
5. Copy the line below. Click in the terminal window, press **Ctrl**, **Shift** and **V** together to paste it, then press **Enter**.

   ```
   chmod +x setupcheck && ./setupcheck
   ```

6. It shows a numbered list of apps. Type the number of your app and press **Enter**.
7. It asks which folder the app's code should go in. Press **Enter** to use the folder it suggests. To pick a different folder, type **b** and press **Enter**, then choose the folder in the window that opens.
8. It lists what it will do to get your computer ready. Press **Enter** and it does it for you. It may ask for your password, and it asks you to sign in to GitHub.
9. When it finishes, a page opens in your web browser and shows the result.

If step 4 does not work because there is no **Open in Terminal**, use the command line way below.

### Using the command line

1. Open a terminal window: press **Ctrl**, **Alt** and **T** together. If nothing opens, open the app called **Terminal** or **Konsole** from your list of apps.
2. Copy the four lines below. Click in the terminal window, press **Ctrl**, **Shift** and **V** together to paste them, then press **Enter**.

   ```
   mkdir -p ~/setupcheck && cd ~/setupcheck
   wget -O setupcheck-linux.zip https://github.com/nicksoph2/setupcheck/releases/download/v0.01-alpha/setupcheck-linux.zip || curl -L -o setupcheck-linux.zip https://github.com/nicksoph2/setupcheck/releases/download/v0.01-alpha/setupcheck-linux.zip
   python3 -m zipfile -e setupcheck-linux.zip .
   chmod +x setupcheck && ./setupcheck
   ```

   This downloads setupcheck into a folder called **setupcheck** in your home folder, unpacks it and starts it.
3. It shows a numbered list of apps. Type the number of your app and press **Enter**.
4. It asks which folder the app's code should go in. Press **Enter** to use the folder it suggests. To pick a different folder, type **b** and press **Enter**, then choose the folder in the window that opens.
5. It lists what it will do to get your computer ready. Press **Enter** and it does it for you. It may ask for your password, and it asks you to sign in to GitHub.
6. When it finishes, a page opens in your web browser and shows the result.

---

## About this version

Tried on real computers: the checks, on Linux and on one Mac with an Apple chip.

Not yet tried on real computers: anything on Windows, installing, downloading an app's
code, the "get ready" script, and building an app.

If something goes wrong, please say what happened on this project's
[Issues page](https://github.com/nicksoph2/setupcheck/issues).

For people who look after an app, and for AI assistants: see
[docs/REFERENCE.md](docs/REFERENCE.md).

For AI agents changing setupcheck itself: see [AGENTS.md](AGENTS.md).

Licence: MIT or Apache-2.0, whichever you prefer.
