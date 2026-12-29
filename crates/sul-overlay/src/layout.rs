use thiserror::Error;
pub const MIN_SIZE: u16 = 20;
pub const FULL: u16 = 1000;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}
impl Rect {
    pub fn new(x: u16, y: u16, w: u16, h: u16) -> Result<Self, LayoutError> {
        let ok = w >= MIN_SIZE
            && h >= MIN_SIZE
            && u32::from(x) + u32::from(w) <= u32::from(FULL)
            && u32::from(y) + u32::from(h) <= u32::from(FULL);
        if ok {
            Ok(Self { x, y, w, h })
        } else {
            Err(LayoutError::BadRect)
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Recording,
    Reading,
    Permissions,
}
impl Light {
    pub const ALL: [Light; 3] = [Light::Recording, Light::Reading, Light::Permissions];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    Owner,
    Ai,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Active {
    pub recording: bool,
    pub reading: bool,
    pub permissions: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub rect: Rect,
    pub visible: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LayoutError {
    #[error("that box is too small or does not fit on the screen")]
    BadRect,
    #[error("an element name is 1 to 32 letters, digits or underscores")]
    BadName,
    #[error("there is already an element with that name")]
    DuplicateName,
    #[error("there is no element with that name")]
    NoSuchElement,
    #[error("only the owner may move the safety lights")]
    NotAllowedForAi,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    lights: [(Light, Rect); 3],
    elements: Vec<Element>,
}
impl Default for Layout {
    fn default() -> Self {
        Self::new()
    }
}
impl Layout {
    pub fn new() -> Self {
        let r = |x, w| Rect { x, y: 10, w, h: 30 };
        Self {
            lights: [
                (Light::Recording, r(10, 30)),
                (Light::Reading, r(50, 30)),
                (Light::Permissions, r(90, 150)),
            ],
            elements: Vec::new(),
        }
    }
    pub fn add_element(&mut self, name: &str, rect: Rect) -> Result<(), LayoutError> {
        let ok = (1..=32).contains(&name.len())
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !ok {
            return Err(LayoutError::BadName);
        }
        if self.elements.iter().any(|e| e.name == name) {
            return Err(LayoutError::DuplicateName);
        }
        self.elements.push(Element {
            name: name.to_owned(),
            rect,
            visible: true,
        });
        Ok(())
    }
    fn find(&mut self, name: &str) -> Result<&mut Element, LayoutError> {
        self.elements
            .iter_mut()
            .find(|e| e.name == name)
            .ok_or(LayoutError::NoSuchElement)
    }
    pub fn move_element(
        &mut self,
        _actor: Actor,
        name: &str,
        rect: Rect,
    ) -> Result<(), LayoutError> {
        self.find(name)?.rect = rect;
        Ok(())
    }
    pub fn set_visible(
        &mut self,
        _actor: Actor,
        name: &str,
        visible: bool,
    ) -> Result<(), LayoutError> {
        self.find(name)?.visible = visible;
        Ok(())
    }
    pub fn move_light(
        &mut self,
        actor: Actor,
        light: Light,
        rect: Rect,
    ) -> Result<(), LayoutError> {
        if actor == Actor::Ai {
            return Err(LayoutError::NotAllowedForAi);
        }
        for l in &mut self.lights {
            if l.0 == light {
                l.1 = rect;
            }
        }
        Ok(())
    }
    pub fn elements(&self) -> &[Element] {
        &self.elements
    }
    pub fn light_rect(&self, light: Light) -> Rect {
        self.lights
            .iter()
            .find(|l| l.0 == light)
            .map(|l| l.1)
            .unwrap()
    }
    pub fn visible_lights(&self, active: Active) -> Vec<(Light, Rect)> {
        self.lights
            .iter()
            .filter(|(l, _)| match l {
                Light::Recording => active.recording,
                Light::Reading => active.reading,
                Light::Permissions => active.permissions,
            })
            .copied()
            .collect()
    }
}
#[cfg(test)]
mod t {
    use super::*;
    fn r(x: u16, y: u16, w: u16, h: u16) -> Rect {
        Rect::new(x, y, w, h).unwrap()
    }
    #[test]
    fn rects() {
        assert!(Rect::new(0, 0, 20, 20).is_ok());
        assert_eq!(Rect::new(0, 0, 19, 20), Err(LayoutError::BadRect));
        assert_eq!(Rect::new(0, 0, 20, 19), Err(LayoutError::BadRect));
        assert!(Rect::new(980, 980, 20, 20).is_ok());
        assert_eq!(Rect::new(981, 0, 20, 20), Err(LayoutError::BadRect));
        assert_eq!(Rect::new(0, 981, 20, 20), Err(LayoutError::BadRect));
        assert_eq!(
            Rect::new(u16::MAX, 0, u16::MAX, 20),
            Err(LayoutError::BadRect)
        );
    }
    #[test]
    fn names() {
        let mut l = Layout::new();
        for bad in ["", "has space", "a-b", "é", &"x".repeat(33)] {
            assert_eq!(
                l.add_element(bad, r(0, 100, 50, 50)),
                Err(LayoutError::BadName),
                "{bad}"
            );
        }
        assert!(l.add_element(&"x".repeat(32), r(0, 100, 50, 50)).is_ok());
        assert!(l.add_element("music_player", r(0, 200, 50, 50)).is_ok());
        assert_eq!(
            l.add_element("music_player", r(0, 300, 50, 50)),
            Err(LayoutError::DuplicateName)
        );
        assert_eq!(l.elements().len(), 2);
    }
    #[test]
    fn ai_and_owner() {
        let mut l = Layout::new();
        l.add_element("music_player", r(0, 200, 50, 50)).unwrap();
        l.set_visible(Actor::Ai, "music_player", false).unwrap();
        assert!(!l.elements()[0].visible);
        l.set_visible(Actor::Owner, "music_player", true).unwrap();
        l.move_element(Actor::Ai, "music_player", r(500, 500, 60, 60))
            .unwrap();
        assert_eq!(l.elements()[0].rect, r(500, 500, 60, 60));
        assert_eq!(
            l.move_element(Actor::Owner, "nope", r(0, 0, 20, 20)),
            Err(LayoutError::NoSuchElement)
        );
        assert_eq!(
            l.set_visible(Actor::Ai, "nope", true),
            Err(LayoutError::NoSuchElement)
        );
        let before = l.clone();
        assert_eq!(
            l.move_light(Actor::Ai, Light::Recording, r(900, 900, 50, 50)),
            Err(LayoutError::NotAllowedForAi)
        );
        assert_eq!(l, before);
        l.move_light(Actor::Owner, Light::Recording, r(900, 900, 50, 50))
            .unwrap();
        assert_eq!(l.light_rect(Light::Recording), r(900, 900, 50, 50));
    }
    #[test]
    fn lights_show_when_active_whatever_else() {
        let mut l = Layout::new();
        assert!(l.visible_lights(Active::default()).is_empty());
        let all = Active {
            recording: true,
            reading: true,
            permissions: true,
        };
        assert_eq!(l.visible_lights(all).len(), 3);
        let rec = l.visible_lights(Active {
            recording: true,
            ..Active::default()
        });
        assert_eq!(rec.len(), 1);
        assert_eq!(rec[0].0, Light::Recording);
        l.add_element("a", r(0, 100, 50, 50)).unwrap();
        l.set_visible(Actor::Ai, "a", false).unwrap();
        assert_eq!(l.visible_lights(all).len(), 3);
        for (_, rect) in Layout::new().visible_lights(all) {
            assert!(Rect::new(rect.x, rect.y, rect.w, rect.h).is_ok());
        }
    }
}
