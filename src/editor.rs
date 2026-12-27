mod editor_camera;
mod editor_state;
mod editor_tab;
mod view_target;

use editor_camera::{editor_camera_input, spawn_editor_camera};
use editor_state::EditorState;
use editor_tab::{EditorTab, EditorTabViewer};
use view_target::ViewTarget;

use crate::{GameViewport, PlayerCamera};

use bevy::{
    camera::CameraUpdateSystems,
    camera_controller::pan_orbit_camera::{DefaultPanOrbitCameraPlugins, SyncCameraPosition},
    image::Image,
    prelude::*,
    render::render_resource::{Extent3d, TextureFormat},
    window::PrimaryWindow,
};
use bevy_inspector_egui::{
    DefaultInspectorConfigPlugin,
    bevy_egui::{
        EguiContext, EguiGlobalSettings, EguiPlugin, EguiPostUpdateSet, EguiPrimaryContextPass, EguiTextureHandle,
        EguiUserTextures, PrimaryEguiContext,
    },
    egui,
};

pub struct EditorPlugin;

#[derive(Component)]
struct EditorCamera;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EditorState>()
            // The config plugin teaches the inspector how to edit basic types, such as numbers and checkboxes
            .add_plugins((EguiPlugin::default(), DefaultInspectorConfigPlugin))
            .add_plugins((MeshPickingPlugin, DefaultPanOrbitCameraPlugins))
            .add_systems(PreStartup, configure_egui)
            .add_systems(PreStartup, setup_view_targets)
            .add_systems(Startup, spawn_editor_camera)
            .add_observer(configure_game_camera)
            .add_systems(EguiPrimaryContextPass, (show_editor, update_game_viewport.after(show_editor)))
            .add_systems(Update, (editor_camera_input.run_if(is_editor_view_visible).before(SyncCameraPosition),))
            .add_systems(
                PostUpdate,
                // `EndPass` is the set in which bevy_egui runs `EguiPrimaryContextPass`, so `show_editor`
                (update_view_targets.after(EguiPostUpdateSet::EndPass).before(CameraUpdateSystems),),
            );
    }
}

/// Egui gets its own camera; the game cameras render to images shown inside the editor
fn configure_egui(mut egui_settings: ResMut<EguiGlobalSettings>) {
    egui_settings.auto_create_primary_context = false;
}

fn show_editor(world: &mut World) {
    let Ok(mut egui_context) = world.query_filtered::<&mut EguiContext, With<PrimaryEguiContext>>().single_mut(world)
    else {
        return;
    };

    let ctx = egui_context.get_mut();

    let mut ui = egui::Ui::new(
        ctx.clone(),
        "editor_viewport".into(),
        egui::UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(ctx.viewport_rect()),
    );

    world.resource_scope::<EditorState, _>(|world, mut editor_state| {
        editor_state.ui(&mut ui, world);
    });
}

fn is_editor_view_visible(editor_state: Res<EditorState>) -> bool {
    editor_state.is_editor_view_visible()
}

/// Lets the game camera render to the image of its tab, as soon as it is spawned.
///
/// An observer and not a startup system: since chapter 13 the player spawns after the first chunks have loaded.
fn configure_game_camera(camera: On<Add<PlayerCamera>>, editor_state: Res<EditorState>, mut commands: Commands) {
    commands.entity(camera.entity).insert(editor_state.game_camera_target());
}

fn update_game_viewport(editor_state: Res<EditorState>, mut game_viewport: ResMut<GameViewport>) {
    let rect = editor_state
        .get_game_view()
        .rect
        .map(|rect| Rect::from_corners(vec2(rect.min.x, rect.min.y), vec2(rect.max.x, rect.max.y)));
    game_viewport.set_embedded(editor_state.is_game_view_active(), rect);
}

fn setup_view_targets(
    mut editor_state: ResMut<EditorState>,
    mut images: ResMut<Assets<Image>>,
    mut egui_textures: ResMut<EguiUserTextures>,
) {
    editor_state.set_game_view(create_view_target(&mut images, &mut egui_textures));
    editor_state.set_editor_view(create_view_target(&mut images, &mut egui_textures));
}

fn create_view_target(images: &mut Assets<Image>, egui_textures: &mut EguiUserTextures) -> ViewTarget {
    let image = images.add(Image::new_target_texture(1280, 720, TextureFormat::Bgra8UnormSrgb, None));
    let texture = egui_textures.add_image(EguiTextureHandle::Strong(image.clone()));
    ViewTarget {
        image,
        texture,
        rect: None,
    }
}

/// Resizes each camera's image to match its tab, and disables cameras whose tab is hidden.
///
/// The editor view also works without a game camera, so since chapter 13 it can show the world being generated.
///
/// Runs between the egui pass, which finds out how large each tab is, and the camera systems, which use the size of the
/// image and skip disabled cameras. So a tab that becomes visible shows its camera in the same frame.
fn update_view_targets(
    editor_state: Res<EditorState>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
    game_camera: Option<Single<&mut Camera, (With<PlayerCamera>, Without<EditorCamera>)>>,
    mut editor_camera: Single<&mut Camera, (With<EditorCamera>, Without<PlayerCamera>)>,
) {
    let scale_factor = window.scale_factor();
    if let Some(mut game_camera) = game_camera {
        update_view_target(editor_state.get_game_view(), scale_factor, &mut images, &mut game_camera);
    }

    update_view_target(editor_state.get_editor_view(), scale_factor, &mut images, &mut editor_camera);
}

fn update_view_target(view: &ViewTarget, scale_factor: f32, images: &mut Assets<Image>, camera: &mut Camera) {
    let Some(size) = view.try_resize(scale_factor) else {
        camera.is_active = false;
        return;
    };

    camera.is_active = true;

    if let Some(mut image) = images.get_mut(&view.image) {
        if image.size() != size {
            image.resize(Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: 1,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::any::TypeId;

    use bevy::camera::RenderTarget;
    use bevy_inspector_egui::inspector_egui_impls::InspectorEguiImpl;

    /// No frame runs, so the plugin works without a window or renderer.
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Shader>()
            .add_plugins(EditorPlugin);
        app
    }

    /// Without the config plugin of the inspector, the values of every resource are read-only error messages.
    #[test]
    fn the_inspector_can_edit_numbers_and_checkboxes() {
        let app = app();

        let registry = app.world().resource::<AppTypeRegistry>().read();
        assert!(registry.get_type_data::<InspectorEguiImpl>(TypeId::of::<f32>()).is_some());
        assert!(registry.get_type_data::<InspectorEguiImpl>(TypeId::of::<bool>()).is_some());
    }

    /// Without the observer the game would render to the window, behind the editor.
    #[test]
    fn the_player_camera_renders_to_the_game_tab() {
        let mut app = app();

        let world = app.world_mut();
        let image = world.resource::<Assets<Image>>().reserve_handle();
        world.resource_mut::<EditorState>().set_game_view(ViewTarget {
            image: image.clone(),
            ..default()
        });

        let camera = world.spawn(PlayerCamera).id();
        world.flush();
        match world.get::<RenderTarget>(camera) {
            Some(RenderTarget::Image(target)) => assert_eq!(target.handle, image),
            target => panic!("the camera renders to {target:?}"),
        }
    }
}
