//! Layer membership and object display metadata, independent of UI styling.

use maxcraft_core::LayerId;

/// Opaque RGB8 display/wire color, not a material or a theme token.
/// No color-space conversion or renderer-specific behavior here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObjectColor([u8; 3]);

impl ObjectColor {
    pub const DEFAULT: Self = Self([192, 192, 192]);

    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self([red, green, blue])
    }

    pub const fn to_array(self) -> [u8; 3] {
        self.0
    }
}

impl Default for ObjectColor {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A visible, unfrozen layer with the default object color by default.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LayerProperties {
    pub hidden: bool,
    pub frozen: bool,
    pub color: ObjectColor,
}

/// Individual object flags and optional color override. None uses the layer.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NodeProperties {
    pub hidden: bool,
    pub frozen: bool,
    pub color: Option<ObjectColor>,
}

/// Resolved properties, computed from the node and its layer on demand.
/// These flags inform future selection/rendering; no edit lock is implied.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectiveProperties {
    pub hidden: bool,
    pub frozen: bool,
    pub color: ObjectColor,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Layer {
    id: LayerId,
    name: String,
    properties: LayerProperties,
}

impl Layer {
    pub(crate) fn new(id: LayerId, name: String, properties: LayerProperties) -> Self {
        Self { id, name, properties }
    }

    pub const fn id(&self) -> LayerId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub const fn properties(&self) -> LayerProperties {
        self.properties
    }

    pub(crate) fn rename(&mut self, name: String) {
        self.name = name;
    }

    pub(crate) fn set_properties(&mut self, properties: LayerProperties) {
        self.properties = properties;
    }
}
