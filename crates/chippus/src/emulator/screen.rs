pub struct Screen {
    buffer: [u8; Self::LEN],
    dirty: bool,
}

impl Screen {
    pub const WIDTH: usize = 64;
    pub const HEIGHT: usize = 32;
    pub const LEN: usize = Self::WIDTH * Self::HEIGHT;

    pub fn new() -> Self {
        Self {
            buffer: [0u8; Self::LEN],
            dirty: true,
        }
    }

    pub fn clear(&mut self) {
        self.buffer.fill(0);
        self.dirty = true;
    }

    pub fn pixels(&self) -> &[u8; Self::LEN] {
        &self.buffer
    }

    pub fn pixel(&self, x: usize, y: usize) -> bool {
        if x >= Self::WIDTH || y >= Self::HEIGHT {
            return false;
        }
        self.buffer[y * Self::WIDTH + x] != 0
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn clear_dirty(&mut self) {
        self.dirty = false;
    }

    pub fn draw_sprite(&mut self, x: u8, y: u8, sprite: &[u8], clip: bool) -> bool {
        let sx = (x as usize) % Self::WIDTH;
        let sy = (y as usize) % Self::HEIGHT;
        let mut collision = false;
        let mut changed = false;

        for (row_idx, &row_byte) in sprite.iter().enumerate() {
            let py = if clip {
                let Some(y_pos) = sy.checked_add(row_idx) else {
                    break;
                };
                if y_pos >= Self::HEIGHT {
                    break;
                }
                y_pos
            } else {
                (sy + (row_idx % Self::HEIGHT)) % Self::HEIGHT
            };

            for col in 0..8 {
                if (row_byte & (0x80 >> col)) == 0 {
                    continue;
                }
                let px = if clip {
                    let x_pos = sx + col;
                    if x_pos >= Self::WIDTH {
                        break;
                    }
                    x_pos
                } else {
                    (sx + col) % Self::WIDTH
                };

                let idx = py * Self::WIDTH + px;
                let was_on = self.buffer[idx] != 0;
                if was_on {
                    collision = true;
                }
                self.buffer[idx] = u8::from(!was_on);
                changed = true;
            }
        }

        if changed {
            self.dirty = true;
        }

        collision
    }
}

impl Default for Screen {
    fn default() -> Self {
        Self::new()
    }
}
