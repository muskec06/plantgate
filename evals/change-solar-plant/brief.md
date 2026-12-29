# A solar plant is rebuilt

`plant.plant` is a solar plant that runs. All of this changes at once:

1. The inverters INV30 to INV35 move to a gateway of their own, 10.0.1.11:502, where they are the
   stations 1 to 6. Their registers stay the same.
2. INV12 and INV13 are replaced by larger ones: 100 kW, a power range of 0..110 kW, and they are too hot
   above 75 C already. Everything else about them stays.
3. Every inverter gets an alarm for each of its four string currents: above 28 A for 10 s, priority medium.
4. The plant meter is replaced. It sends GRID/P, GRID/E, GRID/U and GRID/F as 32-bit floating point
   numbers, already in our units, in this order from input register 30 on, in the same device.
5. The grid breaker Q1 can be commanded, in the device of the meter: open is coil 0, close coil 1, reset
   coil 2. Closing is held back unless the grid voltage is above 360 V and the grid frequency between
   49 and 51 Hz.

Nothing else may change, above all no id: the history hangs on it. The plant must stay short, 800
words at most without comments. `stationowl check` must end without warnings; `stationowl review` may
point at the range of the plant meter, which is not yours to change.
