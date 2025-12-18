# Galileosky Tracking Device Protocol Documentation

## Packet Acknowledgement (Server → Device)

After a TCP connection is established between the tracking device and the server:

1. The device sends a **header packet** (identification packet).
2. The device then sends **main data packets**.
3. **Every packet must be acknowledged by the server**.
4. If the acknowledgement is **not received**, the device **re-sends the same packet**.

This retry mechanism applies to **both header and data packets**.

### Acknowledgement Packet Format

The server confirmation packet has a **fixed length of 3 bytes**.

| Byte # | Length (bytes) | Value  | Description                            |
| -----: | -------------- | ------ | -------------------------------------- |
|      1 | 1              | `0x02` | Acknowledgement packet header          |
|    2–3 | 2              | CRC16  | Checksum of the received device packet |

### CRC Rules for Acknowledgement

* CRC16 is calculated over the **entire received packet**, excluding its own CRC bytes.
* The CRC value is sent in **little-endian** byte order.
* The acknowledgement packet contains **no payload, no length field, and no tags**.

### ACK Packet Example

If the device sends a packet with the following CRC:

```
86 9C
```

The server acknowledgement must be:

```
02 86 9C
```

### Device Retry Behavior

* If acknowledgement is not received, the device retries sending the packet.
* Duplicate packets are expected and must be handled correctly by the server.
* Server implementations should be **idempotent** when processing incoming packets.

---

## Main Packet

* **Structure:** Same as head packet.
* **Purpose:** Sends multiple location/archive records from the device.
* **Records:** Each record contains timestamp, latitude, longitude, altitude, speed, flags, battery, and reserved fields.
* **Encryption:** Optional using **XTEA3** (128-bit blocks, 256-bit key, 32 rounds). Padded with zeros if not multiple of block length.
* **Checksum:** Calculated on entire packet including multiple records. Resent if checksum mismatch occurs.

### Multi-record Main Packet Example

```
01DA83101C04209B...80 91BA
```

* Contains multiple records (~64 bytes each).
* Each record structured like the head packet.
* Sent when sending archive records.

### Single-record / Compressed Packet Example

```
013A00107F042086B...80 D3 54
```

* Usually a single or minimal record.
* First record may define **tags list** or **minimal data set** for subsequent records.
* Smaller packet size, efficient for transmission.

---

## Command Packet (Server → Device)

Commands are sent to the device to perform actions like configuration or requesting data.

### Command Packet Structure

| Field          | Bytes | Description                           |
| -------------- | ----- | ------------------------------------- |
| Header         | 1     | `0x01`                                |
| Length         | 2     | Total packet length                   |
| Tag            | 1     | `03` indicates IMEI                   |
| IMEI           | 15    | Device IMEI in ASCII                  |
| Tag            | 1     | `04` indicates tracking device number |
| Device Number  | 2     | Tracking device number                |
| Tag            | 1     | `E0` indicates command number         |
| Command Number | 4     | Specific command code                 |
| Tag            | 1     | `E1` indicates command text           |
| Command Length | 1     | Length of command text                |
| Command Text   | N     | Command content in ASCII              |
| Checksum       | 2     | CRC16 of entire packet                |

### Command Packet Example

```
01 20 00 03 38 36 38 32 30 34 30 30 35 36 34 37 38 33 38 04 00 00 E0 00 00 00 00 E1 06 73 74 61 74 61
```

* Header: `01`
* Length: `20 00`
* IMEI: `38 36 38 32 30 34 30 30 35 36 34 37 38 33 38`
* Device Number: `00 00`
* Command Number: `00 00 00 00`
* Command Text: ASCII `73 74 61 ...`
* Checksum: `74 61`

### Notes

* The command packet uses **tags** similar to head/main packets.
* Checksum ensures integrity; if incorrect, device ignores the command.
* Commands can include configuration updates, requests for data, or control instructions.

---
