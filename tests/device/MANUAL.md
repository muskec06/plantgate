# EM-3 energy meter — Modbus interface

An invented device, for tests. It is written as makers write; `meter.py` beside it behaves like this.

Modbus TCP, port 502, unit identifier 1. One client at a time. The connection is closed after 5 seconds
without a request. At most 20 registers per request. Registers that are not in the table must not be read
(exception 02). While the meter stores its counters it answers with exception 06; repeat the request then.

Function 04 "Read input registers". The number is the register number as in PLC programs, beginning with 1.

| Number | Name | Type | Unit | Remark |
| --- | --- | --- | --- | --- |
| 30001 | Voltage L1-N | UINT16 | 0.1 V | |
| 30002 | Voltage L2-N | UINT16 | 0.1 V | |
| 30003 | Voltage L3-N | UINT16 | 0.1 V | |
| 30004 | Current L1 | UINT16 | 0.01 A | |
| 30005 | Current L2 | UINT16 | 0.01 A | |
| 30006 | Current L3 | UINT16 | 0.01 A | |
| 30008 | Frequency | UINT16 | 0.01 Hz | |
| 30009 | Active power | SINT32 | 1 W | low word first; negative: feed-in |
| 30013 | Energy, import | UINT64 | 1 Wh | low word first |
| 30017 | Temperature inside | SINT16 | 0.1 °C | |
| 30018 | Temperature, external sensor | SINT16 | 0.1 °C | 8000h: no sensor connected |
| 30019 | Status word | UINT16 | | bit 0 phase missing, bit 1 overload, bit 2 relay closed |

Function 03 "Read holding registers":

| Number | Name | Type | Remark |
| --- | --- | --- | --- |
| 40101 | Operating mode | UINT16 | 0 start, 1 measuring, 2 fault |
