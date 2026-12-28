//! A portable display list. Layout produces logical pixel rectangles; platform
//! renderers implement the drawing and text engine without owning navigation.
pub type Rect = [i32; 4];

pub fn intersect(a: Rect, b: Rect) -> Option<Rect> {
    let x = a[0].max(b[0]);
    let y = a[1].max(b[1]);
    let right = a[0].saturating_add(a[2]).min(b[0].saturating_add(b[2]));
    let bottom = a[1].saturating_add(a[3]).min(b[1].saturating_add(b[3]));
    (right > x && bottom > y).then(|| [x, y, right - x, bottom - y])
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Glass {
        rect: Rect,
        radius: f32,
        from: u32,
        to: u32,
    },
    Fill {
        rect: Rect,
        argb: u32,
        radius: f32,
    },
    Text {
        rect: Rect,
        text: String,
        size: i32,
        argb: u32,
        bold: bool,
        center: bool,
        icon: bool,
    },
    Gradient {
        rect: Rect,
        from: u32,
        to: u32,
        vertical: bool,
    },
    PushClip(Rect),
    PopClip,
}

#[derive(Debug)]
pub struct Scene {
    pub size: (i32, i32),
    pub commands: Vec<Command>,
    clips: Vec<Rect>,
}
impl Scene {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            size: (width, height),
            commands: Vec::with_capacity(256),
            clips: vec![[0, 0, width, height]],
        }
    }
    pub fn visible(&self, rect: Rect) -> bool {
        intersect(*self.clips.last().unwrap(), rect).is_some()
    }
    pub fn push(&mut self, cmd: Command) {
        match cmd {
            Command::PushClip(rect) => {
                let clip = intersect(*self.clips.last().unwrap(), rect).unwrap_or([0, 0, 0, 0]);
                self.clips.push(clip);
                self.commands.push(Command::PushClip(clip));
            }
            Command::PopClip => {
                if self.clips.len() > 1 {
                    self.clips.pop();
                    self.commands.push(cmd);
                }
            }
            Command::Glass { rect, .. }
            | Command::Fill { rect, .. }
            | Command::Text { rect, .. }
            | Command::Gradient { rect, .. } => {
                if self.visible(rect) {
                    self.commands.push(cmd);
                }
            }
        }
    }
    pub fn balanced(&self) -> bool {
        self.clips.len() == 1
    }
}

#[test]
fn clipping_is_nested_and_culls_offscreen_work() {
    let mut scene = Scene::new(800, 600);
    let fill = |rect| Command::Fill {
        rect,
        argb: 0xff000000,
        radius: 0.,
    };
    scene.push(Command::PushClip([20, 100, 500, 300]));
    scene.push(fill([0, 0, 10, 10]));
    scene.push(fill([20, 95, 20, 10]));
    scene.push(Command::PushClip([300, 0, 500, 10]));
    scene.push(fill([300, 0, 10, 10]));
    scene.push(Command::PopClip);
    scene.push(Command::PopClip);
    scene.push(fill([0, 0, 10, 10]));
    assert_eq!(scene.commands.len(), 6);
    assert!(scene.balanced());
}
