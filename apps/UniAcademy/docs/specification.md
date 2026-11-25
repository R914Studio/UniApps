# UniAcademy — Specification

A registration and management system for sports academies. Anyone who runs an academy signs up, creates their academy (or several), invites their staff, and registers players with photos, teams, a training and match schedule, and attendance.

One online backend, several front ends: a **web page** and a **Windows app** first, **iPad and Android tablet** apps later.

_Status: specification, decided with Rafed on 2026-11-24. Steps 1–3 are built (see the README)._

---

## 1. Decisions at a glance

| Topic | Decision |
|---|---|
| Who uses it | Anyone with an academy signs up and creates academies. Each academy's creator (Owner) invites staff. Parent access comes later. |
| Staff roles | Owner, Admin, Coach, Registrar, Viewer (§3) |
| Sign-in | Email + password, or Google |
| Adding staff | Invite by email, with a role |
| Sport | One sport per academy, chosen when it's created |
| Player information | Basics, contact & guardian, sport details, medical & admin (§5.2) |
| Same child in two academies | One shared person, linked to each academy (§5.1) |
| Linking a person | UniAcademy spots a likely existing person while registering and asks whether to use it (§5.4) |
| Player leaves | Archived (kept with history, can be restored) |
| Teams | Tags: a player can be in any number of teams; deleting a team never deletes players |
| Age groups | None: teams and the date of birth (filter by birth year) do that job |
| Registration number | Automatic per academy with its own prefix (e.g. `FCA-0001`), editable, never duplicated |
| Schedule | Training sessions and matches for teams, at venues, with coaches; weekly repeats; matches have opponent, home/away and result |
| Attendance | Present / Late / Absent / Excused, with an optional note |
| Reports | Player list export (Excel/CSV), printable player card (PDF) |
| Payments | Not now |
| Notifications | Not now (planned) |
| Languages | English and Arabic (right-to-left) |
| Look | UniApps layout and design language, in each academy's own colours and logo |
| Backend | Convex (free plan for now; paid later is fine) |
| Web page | React + TypeScript, hosted on Vercel |
| Windows app | The same interface as a Windows program (Tauri), fully usable offline |
| Offline clashes | The app shows both versions and the user picks |
| Size in year one | Small: a few academies, up to ~500 players |
| Business | First used in Rafed's academy, then offered to others as a paid service |

---

## 2. Accounts and sign-in

- **Sign up / sign in** with email + password or with Google. One person can belong to several academies, with a different role in each.
- **Password reset** sends a code by email (the one email UniAcademy must send from day one; see §12).
- After signing in you see **your academies** (the ones you own or were invited to) and can open one or create a new one.

### Invitations
- An Owner or Admin types the staff member's **email** and picks a **role** (and, for a Coach, their teams).
- The invite waits in UniAcademy. When that person signs in (or signs up) with that email, they see "You've been invited to *Academy* as *Coach*" and accept or decline.
- No invite email is sent in the first version (notifications are planned for later); the Owner tells the person to sign in. Invites can be cancelled, and expire after 30 days.

---

## 3. Roles

Each academy has exactly one **Owner** (its creator; ownership can be handed to an Admin). Everyone else has one role:

| Can… | Owner | Admin | Coach | Registrar | Viewer |
|---|:-:|:-:|:-:|:-:|:-:|
| See academy, players, teams, schedule | ✔ | ✔ | own teams¹ | ✔ | ✔ |
| Register and edit players, photos | ✔ | ✔ | — | ✔ | — |
| Archive / restore players | ✔ | ✔ | — | ✔ | — |
| Create, rename, delete teams; put players in teams | ✔ | ✔ | — | ✔ | — |
| Schedule sessions and matches | ✔ | ✔ | own teams | — | — |
| Take attendance, enter match results | ✔ | ✔ | own teams | — | — |
| Export lists, print player cards | ✔ | ✔ | own teams | ✔ | ✔ |
| Edit academy details, venues, colours and look, players table columns | ✔ | ✔ | — | — | — |
| Invite and remove staff, change roles | ✔ | ✔² | — | — | — |
| Delete the academy, hand over ownership | ✔ | — | — | — | — |

¹ A Coach sees only the teams assigned to them, the players in those teams, and those teams' sessions.
² An Admin can't remove the Owner or other Admins.

Medical information is visible to Owner, Admin, Registrar and (for their players) Coaches; Viewers don't see it.

---

## 4. Academies

When creating an academy: **name** and **sport** (required); everything else can be filled in later.

- **Identity:** name, sport, logo, short description, founding date, registration-number prefix (2–4 letters, suggested from the name).
- **Contact & location:** phone, email, website, social links, address, city, country, map location.
- **Venues:** training grounds and halls (name, address, map location, notes). Used by the schedule.
- **Colours and look:** a main, a second and an accent colour, and one of three looks (dark, light, coloured), picked by the Owner/Admin. The app keeps the UniApps layout and readability rules (contrast is checked, and text colours adjust automatically).
- **Players table:** which columns the player list shows after the name, and in what order (narrower screens drop the last ones first).

An Owner can have any number of academies. Deleting an academy asks for its name to be typed, and is final after a 30-day grace period (it can be restored until then).

---

## 5. Players

### 5.1 Shared person, per-academy registration

A **person** exists once in UniAcademy and can be **registered** in several academies (e.g. football in one, swimming in another).

| Shared by all the person's academies | Kept separately by each academy |
|---|---|
| Basics: full name, date of birth, gender, nationality, photo | Registration number, join date |
| Contact & guardians | Sport details |
| Medical | Teams |
| ID / passport number | Schedule and attendance |
| | Notes |
| | Active or archived |

A change to shared information by one academy shows in the others (everyone sees who changed what and when). An academy never sees the person's other academies or anything they keep separately.

### 5.2 Information kept

- **Basics:** first, middle and last name (in English and/or Arabic), date of birth (age shown), gender, nationality, photo.
- **Contact & guardian:** player phone and email; one or more guardians, each with name, relation (father, mother, …), phone, email.
- **Sport details** (fields depend on the academy's sport): position(s), preferred foot/hand, jersey number, height, weight, skill level, and a sport-specific field where it applies (e.g. belt for martial arts, stroke for swimming).
- **Medical & admin:** blood type, allergies, medical conditions, medication, emergency contact (if not a guardian), ID or passport number, join date, notes.

Only first name, last name and date of birth are required.

### 5.3 Photos

- Add a photo by **uploading a file**, the **camera** (webcam on a PC, the camera on a tablet), or **pasting or dragging** a picture.
- Every photo is **cropped to a square** in the form, then stored as a 512 × 512 WebP (around 40–60 KB) plus a 128 × 128 thumbnail for lists. That keeps 500 players under 40 MB, far inside Convex's free 1 GB of file storage.

### 5.4 Finding an existing person while registering

As a new player's details are typed in, UniAcademy checks for a person who is already in the system:

- It compares the player's name, date of birth, ID number, and the player's and guardians' phone numbers and names (ignoring spacing, letter case, Arabic letter variants and phone formatting).
- It only suggests a match when the evidence is strong: the same ID number, or the same name and date of birth plus a matching phone number or guardian.
- The suggestion shows just enough to recognise the person (name, birth year, photo thumbnail, the last digits of a phone number) and asks **"Is this the same person? Use this record"** or **"No, a different person"**.
- Using the record links the person to the academy; the shared information is filled in and the registrar adds the academy's own details.

This lets a person be shared without any academy being able to browse or search another academy's players.

### 5.5 Archive

A player who leaves is **archived**: hidden from normal lists, schedules and attendance, but kept with their history and restorable at any time. Lists have an "Archived" filter. (Permanently deleting a person's data is possible only for an Owner/Admin, and only when no other academy uses the person.)

### 5.6 Lists and search

- Player list as a table (columns chosen in Settings; click a header to sort by it) or as cards; search by name, number or phone; filter by team, birth year, gender, active/archived. The search, filters and headers stay at the top while scrolling.
- Player profile with all information, teams, upcoming sessions and an attendance summary.

---

## 6. Teams

- A team is a **label**: name, colour and coach(es).
- A player can be in **any number of teams**. Adding and removing players is quick (multi-select in the list, or from the player profile).
- **Deleting a team never deletes players**; it only removes the label (and the team's future sessions, after asking).
- Coaches are assigned to teams, which decides what a Coach can see (§3).

---

## 7. Schedule and attendance

- **Events** are training sessions or matches, for one or more teams (or hand-picked players), at a venue, with a start and end time and coach(es).
- **Repeating trainings:** "every Sunday and Tuesday, 17:00–18:30, until 30 June" is created once. A single date can be moved or cancelled without changing the series.
- **Matches** also have an opponent, home or away, competition (optional) and a result (score, notes).
- Views: a week view and a list; filter by team, venue or coach.
- **Attendance:** for each event, the list of its players with **Present / Late / Absent / Excused** and an optional note (e.g. injured). Everyone starts unmarked; "Mark all present" is one tap. Each player's profile shows their attendance rate.

---

## 8. Reports (first version)

- **Player list export** to Excel (.xlsx) and CSV, using the current filters and the chosen columns.
- **Player card PDF:** a printable card or profile with photo, name, registration number, date of birth, teams, academy logo and colours (medical details only if chosen and allowed).

Attendance reports come later.

---

## 9. Languages and look

- **English and Arabic.** Arabic switches the whole layout right-to-left. Names can be entered in both languages. Dates and numbers follow the chosen language.
- **UniApps design language** (layout, components, spacing, the gold-for-active rule), but in each academy's colours with its logo in the header. UniAcademy's own screens (sign-in, list of academies) use the standard UniApps green and gold.

---

## 10. Platforms and architecture

```
            ┌────────────── Convex (cloud) ──────────────┐
            │ database · server functions · file storage │
            │ sign-in (Convex Auth: password + Google)   │
            └──────────────▲───────────────▲─────────────┘
                           │ live          │ sync (offline-first)
              ┌────────────┴───┐   ┌───────┴────────────────────┐
              │ Web page       │   │ Windows app (Tauri)         │
              │ React + TS     │   │ same React interface +      │
              │ on Vercel      │   │ Rust: local SQLite, outbox, │
              └────────────────┘   │ photos cache, sync          │
                                   └─────────────────────────────┘
                                     later: iPad / Android (Tauri 2)
```

- **Backend: Convex.** Database, server functions (all permission checks happen here, never only in the app), file storage for photos and logos, and sign-in through Convex Auth (email + password, Google).
- **One interface for every platform:** React + TypeScript. The web page runs it in the browser; the **Windows app is the same interface wrapped by Tauri**, which is Rust underneath. Tauri 2 also builds iPad and Android apps, so the tablet versions reuse the same screens and the same offline code. This avoids building every screen, the Arabic layout and the academy theming two or three times.
- **Web page** is online only, and always shows live data (Convex pushes changes instantly).
- **Windows app is fully offline-capable** (§11).

---

## 11. Offline (Windows app, later tablets)

- The app keeps a **local copy** (SQLite, in the Rust part of the app) of each academy the user belongs to, limited to what their role can see, plus thumbnails and the photos they've opened.
- Everything works offline: registering and editing players, photos, teams, schedule, attendance. Changes go into an **outbox**, and photos into an upload queue.
- When back online, the app **sends the outbox** and **fetches** everything that changed since the last sync.
- Every field remembers which version it was changed from. If the same field was changed elsewhere in the meantime, the app shows a **clash screen** with both versions side by side (who changed it and when) and the user picks one per field. Non-clashing changes are applied automatically.
- A sync indicator shows online/offline, items waiting to upload, and any clashes needing attention.
- Signing out removes the local copy from the PC.

---

## 12. Privacy and security

- Every request is checked on the server against the user's role and academy (and, for Coaches, their teams).
- Academies never see each other's data; the only cross-academy contact is the limited "is this the same person?" suggestion (§5.4).
- Photos are private: served only through short-lived links to signed-in staff of the player's academies.
- Children's data: the Owner confirms when creating an academy that they have guardians' consent to keep players' information; a person's shared data can be exported or deleted on request.
- **Password reset** needs an email service; Convex Auth works with Resend, whose free plan (3,000 emails a month) is enough.
- The local offline copy on a PC is stored in the user's profile folder; it's removed on sign-out.

---

## 13. Hosting and cost

- **Convex free plan:** roughly 0.5 GB of database and 1 GB of files; plenty for a few academies and ~500 players with the photo sizes in §5.3. Moving to a paid plan later needs no code changes.
- **Vercel free (Hobby) plan** for the web page. It's meant for non-commercial use, so once academies pay for UniAcademy the web page moves to Vercel's Pro plan (or another host such as Cloudflare Pages).
- **Google sign-in** needs a (free) Google Cloud OAuth app; **Windows app** releases go to GitHub Releases like the other UniApps.

---

## 14. Planned for later (not in the first version)

- Parent accounts: parents see their children, schedule and attendance (and approve links between academies).
- Notifications: invite emails, session reminders, changes to the schedule (email and in-app).
- Fees and payments: registration fees, subscriptions, who owes what; later online payment.
- Attendance reports and statistics; match statistics per player.
- Billing for academies (subscriptions to UniAcademy itself).
- iPad and Android tablet apps (from the same code, §10).

---

## 15. Build plan

| Step | What | Result |
|---|---|---|
| 1 | Convex project, data model, sign-in (password + Google), academies, roles and invites | Sign in, create an academy, invite staff |
| 2 | Players: registration form, photos (upload, camera, paste, crop), registration numbers, existing-person check, archive, list and search | Register real players |
| 3 | Teams, venues, academy colours and logo | Organise players |
| 4 | Schedule (repeats, matches) and attendance | Run trainings |
| 5 | Exports (Excel/CSV) and player card PDF; English + Arabic everywhere | First full version on the web (Vercel) |
| 6 | Windows app with Tauri: local copy, outbox, sync, clash screen; installer | Works offline on the academy PC |
| 7 | Trial in Rafed's academy, fixes, then opening it to other academies | |

Each step ends with something usable and tested before the next starts.

---

## 16. Data model (Convex tables)

| Table | Main fields |
|---|---|
| `users` | name, email, image, language (from Convex Auth) |
| `academies` | name, sport, logo, description, founded, contact & location fields, colours (main, second, accent), look, playerColumns, font, regPrefix, nextRegNumber, ownerId, deletedAt |
| `memberships` | academyId, userId, role, teamIds (Coach) |
| `invites` | academyId, email, role, teamIds, invitedBy, expiresAt, status |
| `venues` | academyId, name, address, location, notes |
| `people` | names (EN/AR), birthDate, gender, nationality, photo, contacts, guardians[], medical, idNumber, match keys (normalised name, phones) |
| `registrations` | academyId, personId, regNumber, joinDate, sportDetails, notes, archivedAt |
| `teams` | academyId, name, colour, coachIds |
| `teamMembers` | teamId, registrationId |
| `series` | academyId, repeat rule (days, time, until), template event |
| `events` | academyId, kind (training/match), teamIds, playerIds, venueId, start, end, coachIds, seriesId, opponent, homeAway, result, cancelled |
| `attendance` | eventId, registrationId, status, note, markedBy |
| `changes` | table, id, field, version, changedBy, at (field versions for sync and the change history) |
