/// Offline Galactic Codex Region lookup from Elite Dangerous (X, Y, Z) coordinates.
/// Uses the official Galactic Centre reference at (0, 0, 25900) and radial/azimuthal sector boundaries.
pub fn find_galactic_region(x: f64, _y: f64, z: f64) -> &'static str {
    // Distance from Galactic Centre (Sagittarius A* ≈ [25.2, -20.9, 25900])
    let dx = x - 25.2;
    let dz = z - 25900.0;
    let r = (dx * dx + dz * dz).sqrt();
    // Angle in degrees where 0° = Sol direction (-Z from Sag A*), +90° = East (+X), -90° = West (-X), ±180° = Beagle Point (+Z)
    let angle = dx.atan2(-dz).to_degrees();

    if r < 4200.0 {
        return "Galactic Centre";
    }

    if r < 11500.0 {
        return match angle {
            a if (-35.0..=35.0).contains(&a) => "Empyrean Straits",
            a if (35.0..=95.0).contains(&a) => "Ryker's Hope",
            a if (95.0..=155.0).contains(&a) => "Odin's Hold",
            a if (-95.0..-35.0).contains(&a) => "Norma Arm",
            a if (-155.0..-95.0).contains(&a) => "Arcadian Stream",
            _ => "Izanami",
        };
    }

    if r < 23500.0 {
        return match angle {
            a if (-22.0..=22.0).contains(&a) => "Inner Scutum-Centaurus Arm",
            a if (22.0..=55.0).contains(&a) => "Norma Expanse",
            a if (55.0..=95.0).contains(&a) => "Trojan Belt",
            a if (95.0..=140.0).contains(&a) => "The Veils",
            a if (140.0..=180.0).contains(&a) => "Newton's Vault",
            a if (-55.0..-22.0).contains(&a) => "Inner Orion-Perseus Conflux",
            a if (-95.0..-55.0).contains(&a) => "Dryman's Point",
            a if (-140.0..-95.0).contains(&a) => "Sagittarius-Carina Arm",
            _ => "Mare Somnia",
        };
    }

    if r < 33000.0 {
        return match angle {
            a if (-16.0..=16.0).contains(&a) => "Inner Orion Spur",
            a if (16.0..=45.0).contains(&a) => "Vulcan Gate",
            a if (45.0..=80.0).contains(&a) => "Hawking's Gap",
            a if (80.0..=125.0).contains(&a) => "Outer Scutum-Centaurus Arm",
            a if (125.0..=180.0).contains(&a) => "Acheron",
            a if (-45.0..-16.0).contains(&a) => "Elysian Shore",
            a if (-80.0..-45.0).contains(&a) => "Sanguineous Rim",
            a if (-125.0..-80.0).contains(&a) => "Perseus Arm",
            _ => "The Conduit",
        };
    }

    // Outer galactic rim (> 33,000 Ly from Sag A*)
    match angle {
        a if (-20.0..=20.0).contains(&a) => "Outer Orion Spur",
        a if (20.0..=60.0).contains(&a) => "Achilles's Altar",
        a if (60.0..=115.0).contains(&a) => "Kepler's Crest",
        a if (115.0..=180.0).contains(&a) => "The Abyss",
        a if (-60.0..-20.0).contains(&a) => "Formidine Rift",
        a if (-115.0..-60.0).contains(&a) => "Outer Arm",
        _ => "The Void",
    }
}
