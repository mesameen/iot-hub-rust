# Howen Alarm & Media Notification Message Breakdown

This document explains the relationship between the three Howen messages you shared:

1. **Alarm Data Message**
2. **Image/Video File Generation Notification (Message A)**
3. **Image/Video File Generation Notification (Message B)**

Each section includes:

* Hex payload
* Decoded JSON
* Purpose
* How they link together

---

## 1. Alarm Data Message

**Hex:**

```
48015110600100000100DB0000007B22646574223A7B226964223A22222C226E616D65223A22222C227470223A223637227D2C2264726964223A22222C2264726E616D65223A22222C22647475223A22323032352D31322D31312030393A34363A3438222C226563223A223330222C226574223A22323032352D31322D31312030393A34363A3438222C2266656E63656964223A22222C2273706473223A2230222C227374223A22323032352D31322D31312030393A34363A3438222C2275756964223A223137363534343634303830363730303830383632343330303634343939383339227D0A00...
```

**Decoded JSON:**

```json
{
  "det": { "id": "", "name": "", "tp": "67" },
  "drid": "",
  "drname": "",
  "dtut": "2025-12-11 09:46:48",
  "ec": "30",
  "et": "2025-12-11 09:46:48",
  "fenceid": "",
  "spds": "0",
  "st": "2025-12-11 09:46:48",
  "uuid": "17654464080670080862430064499839"
}
```

**Meaning:**

* This is the *triggering event*, the actual **alarm**.
* `tp = 67` → Alarm Type 67 (depends on Howen alarm catalog)
* The device raises an alarm and *after this*, media (image/video) may be generated.

**Relation:**
This message starts the chain. It tells you **why** the device later generates image/video files.

---

## 2. Media Notification Message – JPG (Image File)

**Hex:**

```
48019210D80000007B226474223A7B226670223A7B226368223A2231222C226475726174696F6E223A2230222C2273697A65223A223137313038222C227374223A22323032352D31322D31312030393A34363A3438227D7D2C226574223A2231323832222C22666E223A222F6D6E742F7364312F5245432D414C41524D2F32303235313231312F3039343634385F36372F305F36345F36375F385F313736353434363430385F302E6A7067222C226674223A2234222C227373223A223137363534343634303830363730303830383632343330303634343939383339227D0A00...
```

**Decoded JSON:**

```json
{
  "dt": {
    "fp": {
      "ch": "1",
      "duration": "0",
      "size": "17108",
      "st": "2025-12-11 09:46:48"
    }
  },
  "et": "1282",
  "fn": "/mnt/sd1/REC-ALARM/20251211/094648_67/0_64_67_8_1765446408_0.jpg",
  "ft": "4",
  "ss": "17654464080670080862430064499839"
}
```

**Meaning:**

* This message tells you **the alarm image file is ready**.
* `ch = 1` → channel 1
* `duration = 0` → image (not video)
* `size = 17108 bytes`
* `fn` → full local path of JPG file
* `ft = 4` → media type = **Image**
* `ss` (session/UUID) matches alarm message → links them.

**Relation:**
This is the **first media file** created right after the alarm.

---

## 3. Media Notification Message – MP4 (Video File)

**Hex:**

```
48019210D70000007B226474223A7B226670223A7B226368223A2231222C226475726174696F6E223A2239222C2273697A65223A22333335393531222C227374223A22323032352D31322D31312030393A34363A3433227D7D2C226574223A2231323832222C22666E223A222F6D6E742F7364312F5245432D414C41524D2F32303235313231312F3039343634385F36372F305F36345F36375F385F313736353434363430382E6D7034222C226674223A2232222C227373223A223137363534343634303830363730303830383632343330303634343939383339227D0A00...
```

**Decoded JSON:**

```json
{
  "dt": {
    "fp": {
      "ch": "1",
      "duration": "9",
      "size": "335951",
      "st": "2025-12-11 09:46:43"
    }
  },
  "et": "1282",
  "fn": "/mnt/sd1/REC-ALARM/20251211/094648_67/0_64_67_8_1765446408.mp4",
  "ft": "2",
  "ss": "17654464080670080862430064499839"
}
```

**Meaning:**

* This is the **alarm-related video clip** created around the same alarm.
* `duration = 9 seconds`
* `ft = 2` → media type = **Video**
* Video timestamp slightly earlier → because it includes pre‑alarm buffered footage.
* Same `ss` as alarm → linked properly.

**Relation:**
This is the **second media file** associated with the same alarm.
Often video is generated *after* the JPG snapshot.

---

## 🔗 How All Three Messages Connect

| Message                  | Type  | Purpose                          | Links By            | Notes                                  |
| ------------------------ | ----- | -------------------------------- | ------------------- | -------------------------------------- |
| **Alarm Message**        | Event | Alarm triggered (type=67)        | `uuid`              | Root cause of media creation           |
| **Media Notification 1** | JPG   | Snapshot created at alarm moment | `ss` (same as uuid) | Zero‑duration image                    |
| **Media Notification 2** | MP4   | Alarm video clip generated       | `ss`                | Duration 9s, includes pre‑alarm buffer |

### Summary Flow

1. Device detects **alarm (type 67)** → sends alarm event.
2. Device instantly captures a **JPG snapshot** → sends JPG notification.
3. Device processes buffered stream into a **video clip** → sends MP4 notification.

All three messages share the same `uuid/ss` so you can group them as:

```
Alarm → Snapshot → Video
```

## Event and Alarm Codes

### Event Type Codes (`ec`)

| Value | Description               |
| ----- | ------------------------- |
| 0     | Unknown                   |
| 1     | Video lost                |
| 2     | Motion detection          |
| 3     | Video blind               |
| 4     | Input trigger             |
| 5     | Emergency alarm           |
| 6     | Low speed alarm           |
| 7     | Over speed alarm          |
| 8     | Low temperature alarm     |
| 9     | High temperature alarm    |
| 10    | Humidity alarm            |
| 11    | Parking over time         |
| 12    | Acceleration alarm        |
| 13    | GEO fencing               |
| 14    | Electronic route          |
| 15    | Abnormal open/close door  |
| 16    | Storage abnormal          |
| 17    | Fatigue driving           |
| 18    | Fuel consumption abnormal |
| 19    | ACC off                   |
| 20    | GPS module abnormal       |
| 21    | Front panel open          |
| 22    | Swipe card                |
| 23    | IButton                   |
| 24    | Harsh acceleration        |
| 25    | Harsh braking             |
| 26    | Low speed warning         |
| 27    | High speed warning        |
| 28    | Voltage alarm             |
| 29    | People counting           |
| 30    | DMS / ADAS alarm          |
| 31    | ACC ON (boot report)      |

---

### Alarm Type Codes (`tp` when `ec = 30`)

| Value | Description                      |
| ----- | -------------------------------- |
| 2     | Lane departure warning           |
| 4     | Pedestrian collision alarm       |
| 7     | Front vehicle start (FVS)        |
| 17    | Forward collision warning (FCW)  |
| 18    | Headway monitoring warning (HMW) |
| 33    | Fatigue driving                  |
| 34    | Phone call                       |
| 35    | Smoking                          |
| 65    | Eye closed                       |
| 66    | Yawning                          |
| 67    | Camera cover                     |
| 68    | Distracted driving               |
| 69    | Seat belt not fastened           |
| 70    | No driver                        |
| 72    | Driver shift                     |
| 73    | Driver back                      |
| 80    | Infrared sunglasses              |
| 81    | Driver ID success                |
| 82    | Driver ID failed                 |

These align with the enums implemented in the source code.
