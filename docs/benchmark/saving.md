# Save/load measurement

2027-01-01, AMD Ryzen 7 5700X, Linux, Rust release test profile, `/tmp`
tmpfs. `cargo test --release --locked save::tests::measure_save_load --
--ignored --nocapture` performed 20 sequential saves and 20 loads of the same
8,846-byte staged fixture. Mean save including validation, backup rotation and
file synchronization: **0.252 ms**. Mean load including parsing and validation:
**0.097 ms**.

The fixture includes two edited chunks, inventory, equipment, two containers,
a crop, one managed animal and two drops. It is a warm-cache, small-world
measurement, not an upper bound or a prediction for physical disks. The debug
test profile measured 1.707 ms save and 0.668 ms load for an 8,845-byte
fixture on the same machine. No offline or large-world scaling is measured.

## Native restart evidence

On the same machine with an NVIDIA RTX 5060 and Vulkan, the debug-tools
capture replay ran two separate application processes with executable-relative
storage in an isolated directory. The first process gathered wood and stone
and crafted a pickaxe through simulated keyboard input. The chest and its
contents, bench, torches, and growing crop were **staged**, not earned or
planted by the replay. It traveled Surface → Iron → Surface through stairs,
saved, and exited via Save and Quit. The executable and saves were copied
together; the second process started from `/`, loaded the world, opened the
container, traveled to Iron, and saved and quit again.

- [Before saving: homestead and crop](saving/before-save.png)
- [Save feedback](saving/save-feedback.png)
- [Restored homestead](saving/restored-homestead.png)
- [Restored inventory](saving/restored-inventory.png)
- [Restored container](saving/restored-container.png)
- [Restored Iron layer](saving/restored-other-layer.png)

The screenshots are scripted native gameplay, not a human playtest. Automated
input tests exercise gamepad bindings; no physical gamepad test was performed.
