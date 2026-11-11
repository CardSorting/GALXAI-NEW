<!-- [LAYER: UI] -->
# Commission 13 Infrastructure Scaling Economics

The run emits 105 scaling rows: seven profiles × five GALX candidates × fixed, horizontal, and vertical policies. Horizontal and vertical cases replay the configured rising and falling demand steps, hold each step for the cooldown interval, and only downscale after the low-demand delay. They use a synthetic linear capacity-unit assumption, a 70% threshold, and a $120 monthly unit price.

For the provider-limited repetitive curve, the model estimates eight direct capacity units versus three for JoyRide plus Single-flight at the configured 12 RPS peak. That represents five units, or $600 per month, of modeled expansion capacity. The fixed-capacity policy keeps both at one unit and reports zero immediate savings. The model reports no observed invoice reduction and does not claim an actual procurement delay.

Scale costs are scenario values, not vendor quotes. This study does not calibrate real autoscaler control loops, reservations, instance boot times, or scale-down billing. See [scaling results](COMMISSION-13-RESULTS.json).
