# factory-supply

The power supply of a small factory: an intake of 20 kV with an energy meter and an earthing switch,
two transformers, a main switchboard with two busbars and a coupler, and four shops with their motors,
drives and ovens. 15 feeders, all of one template.

`plant.plant` is the factory. The other `.plant` files are templates as `stationowl template` gives
them; the addresses of the registers in them are ours and fit no product.

- `plant.req`: what the supply must do. `stationowl verify examples/factory-supply`
- `transformer-lost.scenario`: transformer 1 trips and the coupler is closed.
  `stationowl sim examples/factory-supply --scenario examples/factory-supply/transformer-lost.scenario`

The coupler is written from busbar 1 to busbar 2. When power goes the other way, its value is negative.

All names, limits and addresses are invented. The simulator shows what depends on what; it does not
calculate a network, a short circuit or a protection.
