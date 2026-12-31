# well-field

Three wells out in the field pump into a tank. The controllers of the wells tell their values to an
MQTT broker, one JSON message for a pump; the tank is read over Modbus TCP. One template with
`{number}` in its topics holds for all wells.

All names, limits, topics and addresses are invented.

`stationowl serve examples/well-field --simulate`
