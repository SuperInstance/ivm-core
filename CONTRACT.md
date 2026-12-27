# ivm-core — contract

After any sequence of apply_left/apply_right/apply, verify() == true: maintained view == recompute() exactly (integer multiplicities, zero tolerance).

Non-goals and limitations: see README "Honest limitations" —
they are part of the contract, not fine print. A behaviour not
promised here may change in any 0.x release; a behaviour promised
here changing is a bug.
