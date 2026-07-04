use godot::{
    classes::{ISprite2D, Sprite2D, Texture2D},
    prelude::*,
};
use rand::{RngExt, SeedableRng, rngs::StdRng};

#[derive(GodotClass)]
#[class(base=Sprite2D)]
pub struct Entity {
    base: Base<Sprite2D>,
}

#[godot_api]
pub impl ISprite2D for Entity {
    fn init(base: Base<Sprite2D>) -> Self {
        Self { base }
    }

    fn ready(&mut self) {
        let loaded_texture: Gd<Texture2D> = load("res://icon.svg");
        self.base_mut().set_texture(&loaded_texture);
    }
}

#[godot_api]
impl Entity
{
    pub fn load(&mut self, seed: u64)
    {
        let mut sub1_rng = StdRng::seed_from_u64(seed * 11 % 100_003);
        let mut rng = StdRng::seed_from_u64(sub1_rng.random());

        let i: f32 = rng.random_range(0.9..=1.1);
        self.base_mut().set_scale(Vector2::new(i, i));

        let color = Color::from_hsv(
            rng.random_range(0.0..=1.0),
            rng.random_range(0.6..=0.8),
            rng.random_range(0.8..=1.0),
        );
        self.base_mut().set_modulate(color);
    }
}
