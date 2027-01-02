#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuirksPreset {
    CosmacVip,
    SuperChip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quirks {
    pub vf_reset: bool,
    pub memory_increment_i: bool,
    pub shifting_uses_vy: bool,
    pub jumping_uses_vx: bool,
    pub clip_sprites: bool,
    pub wait_for_key_release: bool,
}

impl Quirks {
    pub const fn cosmac_vip() -> Self {
        Self {
            vf_reset: true,
            memory_increment_i: true,
            shifting_uses_vy: true,
            jumping_uses_vx: false,
            clip_sprites: true,
            wait_for_key_release: true,
        }
    }

    pub const fn super_chip() -> Self {
        Self {
            vf_reset: false,
            memory_increment_i: false,
            shifting_uses_vy: false,
            jumping_uses_vx: true,
            clip_sprites: false,
            wait_for_key_release: false,
        }
    }

    pub const fn from_preset(preset: QuirksPreset) -> Self {
        match preset {
            QuirksPreset::CosmacVip => Self::cosmac_vip(),
            QuirksPreset::SuperChip => Self::super_chip(),
        }
    }

    pub fn preset(&self) -> Option<QuirksPreset> {
        if *self == Self::cosmac_vip() {
            Some(QuirksPreset::CosmacVip)
        } else if *self == Self::super_chip() {
            Some(QuirksPreset::SuperChip)
        } else {
            None
        }
    }
}

impl Default for Quirks {
    fn default() -> Self {
        Self::cosmac_vip()
    }
}
