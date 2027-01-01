//! The Elder Scrolls: Arena (`ACD.EXE`, the CD version), ported: its first dungeon's gameplay as a
//! simulation that `rrc compare` checks against the original tick by tick (Rrecreate's DESIGN.md Ã‚Â§6, Ã‚Â§7).
//!
//! A tick ends where `world_loop`'s wait for the timer is over (ACD.EXE+0A446); its inputs are the timer
//! count, the key states and queue, and the mouse (`knowledge/ticks.toml`). The state is what
//! `mapping.toml` maps; `notes/state.md` says what each part is and how it was found.
//!
//! A pass runs, from the sync point: the creatures (`update_actors`, `creatures.rs`), the 3D view, the
//! player's movement (`move_player`, `movement.rs`), the command keys, then the wait for the timer
//! (`rrc pass cell --tick 404` lists it). The port starts from a transplant of the original's state.
//!
//! A screen the command keys open over the world (the game menu) waits for a click in `wait_for_click`
//! (ACD.EXE+16F91), and each poll of it where the mouse or a key changed is a tick of its own (`click`): the
//! world's pass stops where the screen opens, each click tick is one poll, and the pass goes on from there
//! when the screen closes (`Modal`, `Rest`). A transplant is from a `play` tick.
//!
//! This is the port's core (Rrecreate D303): what the port has beside the original's game is in `mods/`, which it knows
//! nothing of, and the program with both in `app/`.

pub mod actions;
mod artifacts;
mod attack;
mod attributes;
pub mod given;
mod automap;
pub mod between;
mod music;
mod narration;
mod story;
mod cinematic;
mod flc_player;
mod buttons;
mod calendar;
mod choice;
mod clicks;
mod codes;
mod collision;
mod combat;
mod commands;
mod creation;
mod creatures;
mod drawn;
mod transitions;
mod editor;
mod encounters;
mod finer;
mod floor;
mod fog;
mod inf;
mod interface;
mod items;
mod listbox;
mod live;
mod location;
mod logbook;
mod jobs;
mod levelup;
mod loot;
mod made;
mod making;
mod main_menu;
mod menus;
mod missiles;
mod movement;
mod new_game;
mod outdoors;
mod people;
mod places;
mod planes;
mod polygons;
mod random;
mod regions;
mod repair;
mod rest;
mod riddle;
mod ruler;
mod saves;
mod saving;
mod setup;
mod sheet;
mod sheet_page;
mod sky;
mod sound;
mod spell_effects;
mod spellmaker;
mod spells;
mod startup;
mod status;
mod status_effects;
mod store;
mod tavern;
mod temple;
mod theft;
mod guild;
mod haggle;
mod quest;
mod snow;
mod talk;
mod template;
mod texts;
mod textures;
mod travel;
mod using;
mod view;
mod wake;
mod wild;
mod work;
mod days;
mod death;
mod journey;
mod worldmap;

// What the settings' look is made of (Rrecreate D309): the game's files, and a screen of its own.
pub use interface::main_menu;
pub use texts::game_file;

use rrc_runtime::{Simulation, Tick};
use serde::{Deserialize, Serialize};

use calendar::{Calendar, Clock};
use clicks::{Picking, View};
use combat::{Fighter, Weapon};
use commands::{Commands, Keys};
use movement::{Mouse, Movement, Walker, view_position};
use random::Random;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Arena {
    pub player: Player,
    /// `moved_position`: the view's place. world_loop sets it after move_player each pass (+0A3AA: the player's
    /// position; +0A919: 14 units behind it), and the next pass's creatures, steps and view start from it;
    /// writing SAVEGAME puts the player's own there (+0A961).
    pub moved: Position,
    /// The walk's steps (ACD.EXE+0FCF6).
    pub steps: sound::Steps,
    /// The sounds the pass started (`play_sound`): the scene's, for the presentation to sound.
    #[serde(default)]
    pub sounds: Vec<sound::Started>,
    /// Where this pass's own sounds begin among them: a level entered within the tick starts a pass of its own, the
    /// sounds before it still the tick's (`play_sound` takes one started in the pass for one still playing).
    #[serde(default)]
    pub sounds_pass_from: usize,
    /// The chunks of a cinematic's narration the pass started, before the world's own sounds (`narration.rs`).
    #[serde(default)]
    pub narrated: Vec<sound::Started>,

    /// A cinematic the pass played, and the frames it showed (`cinematic.rs`): the presentation's to draw.
    #[serde(default)]
    pub cinematic: Option<cinematic::Cinematic>,
    /// The new game's story the pass showed (`story.rs`): the presentation's to draw; and played live, where it is.
    #[serde(default)]
    pub story: Option<story::Story>,
    #[serde(default)]
    pub live_story: Option<story::Live>,
    /// A cinematic played live, frame by frame at the ticks of its own wait (`cinematic`).
    #[serde(default)]
    pub live_cinematic: Option<cinematic::Live>,
    /// The shows and cinematics a pass played in turn (the main quest's ending): the presentation's to draw.
    #[serde(default)]
    pub pass_shows: Vec<story::PassShow>,
    /// The first of a pass's two cinematics (the vision's at level 1), the second in `cinematic`: the presentation's.
    #[serde(default)]
    pub cinematic_first: Option<cinematic::Cinematic>,
    /// `text_buffer_first` (DS:1044): the first byte of the buffer the game makes its texts in, as the last of the
    /// screens and lists that use it left it (`texts_made`): the row of a list of one is read there (quirk
    /// `single_spell_stale_row`).
    #[serde(default)]
    pub texts_first: u8,
    /// The 15 NPCs and 8 enemies (`actors`).
    pub actors: Vec<Actor>,
    /// `hit_effects`: a hit's blood, one per actor.
    pub hit_effects: Vec<Actor>,
    /// `actor_cells`: each actor's cell key ((x >> 7) * 2 + (y >> 7) * 256), 0xFFFF for none.
    pub actor_cells: Vec<u16>,
    /// `creature_near`: a creature came within 170 of the view this pass (the music clears it).
    pub creature_near: u8,
    pub music: Music,
    /// The level's floor layer (FLOR), as `map`.
    pub floor: Option<Vec<u16>>,
    /// The enemies' records (`creature_data_segment`'s), when a level has them.
    pub creatures: Option<Vec<Creature>>,
    /// The level's 128 x 128 cells, by row (y) then column (x).
    pub map: Option<Vec<u16>>,
    /// The level's second map (MAP2, DS:D748's segment): a town's upper floor.
    #[serde(default)]
    pub map2: Option<Vec<u16>>,
    /// The snow's flakes or the rain's drops (DS:E05E, `snow.rs`).
    #[serde(default)]
    pub drops: Vec<u16>,
    /// The main quest's bytes, DS:0F76 to 0F7F (`quest.rs`).
    #[serde(default)]
    pub main_quest: Vec<u8>,
    /// The building's keeper's click ran the main quest's step (`+1F6F0`): the port's own, for its set-up's.
    #[serde(default)]
    pub quest_at_click: bool,
    /// The text engine's globals (`codes.rs`): the gender of its pronouns, a name's seeds.
    #[serde(default)]
    pub codes_kept: codes::Kept,
    /// DS:A914 (`clip_rect`): the drawing clip (x0, y0, x1, y1), carried at a transplant. world_loop's view_clip
    /// (+0A5D1) keeps it in DS:BA58 (`clip_kept`) and makes the view's its own for the view and move_player; +0A606
    /// puts the kept one back for the command keys, whose boxes are centred in it.
    #[serde(default = "screen_clip")]
    pub clip: Vec<u16>,
    #[serde(default = "screen_clip")]
    pub clip_kept: Vec<u16>,
    /// `pointer_drawn`'s 400h (DS:A902): set as a cinematic plays (`+23086`; the class's questions too, `+223E5`, not
    /// ported), cleared for the quest's ending's FLCs (`+1F2D2`, `+1F429`; `+1EE24` too, before a cinematic sets it
    /// again). With it an FLC played once (`+0618F` with AX 2) goes over the buffer in the clip, colour 0 left out
    /// (`+05A6A`); without, the buffer is cleared for it. Nothing else clears it: the intro after the player's death
    /// plays over what the screen held.
    #[serde(default)]
    pub flc_over: u16,
    /// DS:3B07 & 1: the first game's state made (`+2204C` sets it, and with it does nothing again: a game loaded or
    /// started from the main menu after the player's death keeps the clock, the weather and the records it had).
    #[serde(default)]
    pub first_game_done: u8,
    /// DS:C3B0: world_loop's task as a level loads (`+0A529`, `+0A4D8`), `dungeon_loaded`'s (+04632): none from
    /// power-on, set by world_setup (`+22A63`) and never cleared, so a game loaded from the main menu after the
    /// player's death runs it before the game is read.
    #[serde(default)]
    pub level_task: u16,
    /// The game's loop over places: the town's grid, the place's weather, the leaving's task (`places.rs`).
    #[serde(default)]
    pub town: places::Town,
    /// The wilderness: its grid of chunks and the window the map is of it (`wild.rs`).
    #[serde(default)]
    pub wild: wild::Wild,
    /// A made dungeon: its seed and its stairs (`made.rs`).
    #[serde(default)]
    pub made: made::Made,
    /// The piles of gold and items on the levels (`making.rs`).
    #[serde(default)]
    pub piles: making::Piles,
    /// A service's screen while it is open (`store.rs`).
    #[serde(default)]
    pub store: Option<store::Store>,
    /// A new level's screen while it runs, and the levels a minute's check gained (`levelup.rs`).
    #[serde(default)]
    pub level_up: Option<levelup::LevelUp>,
    /// A body's list while it waits (`loot.rs`).
    #[serde(default)]
    pub loot: Option<loot::Loot>,
    /// The day's jobs (`jobs.rs`).
    #[serde(default)]
    pub jobs: jobs::Jobs,
    /// The tavern's screens while they run, and the room the player has (`tavern.rs`).
    #[serde(default)]
    pub tavern: Option<tavern::Tavern>,
    #[serde(default)]
    pub room: tavern::Room,
    /// The temple's screens while they run, and the day's blessing (`temple.rs`).
    #[serde(default)]
    pub temple: Option<temple::Temple>,
    /// The mages' guild's screens while they run (`guild.rs`).
    #[serde(default)]
    pub guild: Option<guild::Guild>,
    /// DS:13CA, DS:13CB (`haggle_margins`): the margins a haggle takes, as a service's set-up drew them (`+16438`) or
    /// the last haggle began with them (`+19999`).
    #[serde(default)]
    pub haggle_margins: [u8; 2],
    /// DS:12BC (`loot_kind`), a byte several routines share: what a loot's list was opened from (`+24658`: a
    /// monster's race, a person's class, a key's number, a pile's kind), a tavern room's file read (`+1D98C`: 1, else
    /// 0; the room's time up, `+1DB58`: 0), and the counter of the guild's exchange sorts (`+1C347`, `+1D1D3`: 0 at
    /// their ends, two or more to sort). The tavern's menu and rest read it as the room's file; a key's message
    /// (`+24E09`) is boxed while it isn't 0, else put on the status line.
    #[serde(default)]
    pub loot_kind: u8,
    /// DS:13CC (`scratch_level`), a byte many routines share: a service's stock level (`+163E7`: the store's, the
    /// tavern keeper's, the guild's), an item maker's level (`+201C9`, `+201F2`, `+20262`, `+2028E`: 20 with a piece
    /// or kind asked, `+20272`, `+20304`; `+1D188`'s magic item), a treasure's (`+2469C`: its level; `+2474C`,
    /// `+247F8`: 16), a creature's loot (`+2509F`: its level + 1; `+250F0`: 16), a lock's level (`+04089`, the door's
    /// text `+23775`, a chest's `+29A0C`), the key a door takes (`+28D43`) and a citizen robbed (`+200BD`). The
    /// guild's stock read back within a day goes by what its last writer left (quirk guild_stock_terms_left).
    #[serde(default)]
    pub scratch_level: u8,
    /// A citizen's talk while it runs (`talk.rs`).
    #[serde(default)]
    pub talk: Option<talk::Talk>,
    /// DS:A23E as Where is... wrote it last, the town's names (`talk.rs`, `+1FE4D`, `+1FED4`, `+1FF3E`), which a
    /// directions' note copies from: the port's own, unmapped; none since the port started.
    #[serde(default)]
    pub where_names: Vec<u8>,
    /// A text's pages in the services' bar not shown yet (`+167C8`, `page_wait`), and whether its row (`+17941`) is
    /// to follow the last: the port's own, unmapped (`store.rs`, `bar_lines`).
    #[serde(default)]
    pub bar_pages: Option<store::BarPages>,
    /// The main quest's favour's box while it waits (`quest.rs`).
    #[serde(default)]
    pub quest: Option<quest::Asked>,
    /// The world map while it shows (`worldmap.rs`).
    #[serde(default)]
    pub world_map: Option<worldmap::WorldMap>,
    /// DS:193D: the journey's destination's province (`+147A9` reads it): the world map's selection clears it
    /// (`+27719`, as the map opens and after a journey), a place picked sets it (`+27342`), and so does a job's
    /// journey (`+1B55F`); the world map's destination has it too while the map shows.
    #[serde(default)]
    pub destination_province: u8,
    /// DS:1929 and DS:193E: the destination's name and place, cleared with it (`+27719`), set by a place picked
    /// (`+2755A`), the place by a job's journey too (`+1AB24`, `+1B54C`); DS:47E1: the province the world map showed
    /// last (`+270F6`, `+2778B`). A dungeon's location is made of them (`+1544C`).
    #[serde(default)]
    pub destination_name: Vec<u8>,
    #[serde(default)]
    pub destination_place: Vec<u16>,
    #[serde(default)]
    pub province_shown: u8,
    /// DS:47DD, 47DF: the place on the world's map `+156D1` found a climate at last, x and y (`location.rs`): what
    /// `+26C29` reads the player's chances from, at some levels (`status_effects.rs`).
    #[serde(default)]
    pub climate_place: Vec<u16>,
    /// DS:191E: the province whose record (DS:1429, CITYDATA's 4CCh bytes) `+14758` read last. What reads DS:1429
    /// without reading it first (`%rcn`'s city, `+2E6E7`; `%cn2`'s nearest place, `+12388`) reads that province's.
    #[serde(default)]
    pub province_loaded: u8,
    /// DS:1404: the passes of quests' encounters (`+1A083`) to the next one tried: 5 at a journey's arrival (`+04B33`),
    /// 0Ah as a palace's job is made (`+1ADF3`) and as a game is loaded (`+264D7`), 10 to 29 after each tried.
    #[serde(default)]
    pub quest_countdown: u8,
    /// The palace's ruler's boxes while they wait (`ruler.rs`).
    #[serde(default)]
    pub ruler: Option<ruler::Ruler>,
    #[serde(default)]
    pub blessing: temple::Blessing,
    #[serde(default)]
    pub levels_gained: u8,
    /// DS:8812: B, Q and X held toggle it (`+04B7F`); while set each pass draws the level's map over the buffer
    /// (`+04F72`).
    #[serde(default)]
    pub map_overlay: u8,
    pub random: Random,
    pub clock: Clock,
    pub counts: Counts,
    pub flags: Flags,
    pub movement: Movement,
    pub weapon: Weapon,
    pub mouse: Mouse,
    pub keys: Keys,
    pub view: View,
    pub sight: Sight,
    pub settings: Settings,
    pub message: Message,
    /// Whether this pass showed the cell's message (command_keys' +00550): the scene's, unmapped.
    #[serde(default)]
    pub message_shown: bool,
    /// A riddle's answer's editor running (`+29852`'s `+09EE5`).
    #[serde(default)]
    pub riddle_editor: Option<editor::Running>,
    /// Whether this pass showed the game menu (the hotkeys' Esc): the scene's, unmapped (serialized all the
    /// same: a fed field rebuilds the state from its serialization each tick).
    #[serde(default)]
    pub menu_shown: bool,
    /// Where the game menu's poll drew the pointer this pass (a button may move the mouse after): the scene's.
    #[serde(default)]
    pub menu_pointer: Option<(u16, u16)>,
    /// The settings as the game menu's last poll this pass copied them to the screen (+16FA2): a held button's last
    /// round drew its step into the buffer after (+25C28, +25C68), which the next poll copies. The scene's.
    #[serde(default)]
    pub menu_settings: Option<Settings>,
    /// Whether this pass went on after a screen the view's pick opened closed (a service's: from +049D6, past the
    /// compass's +04957): the scene's.
    #[serde(default)]
    pub picked_closed: bool,
    /// Whether this pass went on after the world map a quest dungeon's way out opened closed (`+04563`, in the
    /// movement): its command keys draw the weapon after the screen read back. The scene's.
    #[serde(default)]
    pub exit_closed: bool,
    /// The screen that closed in it was a bar button's (`Rest::from_bar`): no zones' pointer after it. The scene's.
    #[serde(default)]
    pub exit_from_bar: bool,
    /// The screen open over the world, whose wait for a click the original is in at a `click` tick; the
    /// port's own, unmapped (the original keeps it on its stack).
    #[serde(default)]
    pub modal: Modal,
    /// What the world's pass a screen stopped goes on with when the screen closes.
    #[serde(default)]
    pub rest: Option<Rest>,
    /// The original's memory in a saved game's blocks that the port doesn't model, as it came (Rrecreate
    /// D126): `mapping.toml`'s `[[carry]]`, or the save it loaded.
    #[serde(default)]
    pub saved: saves::Carried,
    /// The saved games' bookkeeping (`game_number`, `save_slot`, `loaded_flag_80`, `save_names`, its digits).
    #[serde(default)]
    pub games: saving::Games,
    /// The command line's sound options (`music_driver`, `digital_driver`, their ports, IRQs and DMA channels).
    #[serde(default)]
    pub sound_options: startup::SoundOptions,
    /// The current location's record's province, kind and id.
    #[serde(default)]
    pub location: location::Location,
    /// The start-up loaded a digital driver, whose detection and set-up each played its check (`+2FD54`): the
    /// presentation's, the port's own.
    #[serde(default)]
    pub digital_checked: bool,
    /// `digital_driver_memory` (DS:8F62) set: a digital driver loaded (`+2FD54`), which `+23CEA` tests before a sample.
    #[serde(default)]
    pub digital_loaded: bool,
    /// The paragraphs of the original's heap the guild's spell pages left allocated (quirk guild_spell_page_leaks):
    /// the port has no heap, so it counts them, the port's own.
    #[serde(default)]
    pub heap_leaked: u32,
    /// The segments DOS gave the level's map in the pass, in their order (hooks `map_allocated` and `map_read_back`),
    /// for `map_block`: the pass's inputs, not state.
    #[serde(skip)] // not fed: each pass sets it from its inputs before it is read
    pub map_blocks: std::collections::VecDeque<u16>,
    /// The segments DOS gave spells' pages' blocks in the pass, in their order (hook `spell_page_block`), for the
    /// sheet's spellbook (`Arena::loot_kind`): the pass's inputs, not state.
    #[serde(skip)] // not fed: each pass sets it from its inputs before it is read
    pub page_blocks: std::collections::VecDeque<u16>,
    /// The save screen, while it is open: the port's own, unmapped.
    #[serde(default)]
    pub saving: Option<saving::Saving>,
    /// DROP TO DOS's choice box, while it waits (`menus.rs`): the port's own, unmapped.
    #[serde(default)]
    pub dropping: bool,
    /// The program ended (DROP TO DOS, `+220CD`): a played port exits.
    #[serde(default)]
    pub ended: bool,
    /// The character sheet, while it is open: the port's own, unmapped.
    #[serde(default)]
    pub sheet: Option<sheet::Sheet>,
    /// The screens of buttons (`button_flags`, `button_index`; the screens open, the port's own).
    #[serde(default)]
    pub buttons: buttons::Buttons,
    /// Where the character's creation waits, and its name's editor: the port's own.
    #[serde(default)]
    pub creation: creation::Creation,
    #[serde(default)]
    pub naming: creation::Naming,
    #[serde(default)]
    pub creating: creation::Making,
    #[serde(default)]
    pub asking: creation::Asking,
    /// The list box's rows and thumb (`class_list_rows`, `class_list_thumb`).
    #[serde(default)]
    pub list: listbox::ListBox,
    /// The automap, while it shows: the port's own, unmapped.
    #[serde(default)]
    pub automap: Option<automap::Automap>,
    /// `automap_seen` (EMS handle 1's page 44h, Rrecreate D172): how well each of the level's 128 x 128 cells was
    /// seen, by row then column (0 never, 7, 0Eh, 15h).
    #[serde(default)]
    pub automap_seen: Vec<u8>,
    /// The running game's AUTOMAP file as the level entered keeps it.
    #[serde(default)]
    pub automap_file: automap::AutomapFile,
    /// The music driver (`SBP2FM.ADV`, `notes/music.md`): its state, and the pass's OPL writes.
    #[serde(default)]
    pub music_driver: music::Driver,
    /// The logbook, while it shows: the port's own, unmapped.
    #[serde(default)]
    pub logbook: Option<logbook::Logbook>,
    /// The spells' records and the last chosen.
    #[serde(default)]
    pub spells: spells::Spells,
    /// The panel's list box (DS:5AF4): `panel_list_rows`, `panel_list_thumb`.
    #[serde(default)]
    pub panel_list: listbox::ListBox,
    /// Missiles flying and the moving lights.
    #[serde(default)]
    pub missiles: missiles::Missiles,
    /// `missile_hit`: the actor in a missile's cell as it was last tested (FFFFh none): the port's own, unmapped.
    #[serde(default)]
    pub missile_hit: u16,
    /// A spell at a place or on the caster the walker's click threw (`spell_thrown`), the moved position it found, and
    /// a status line's text not in the data segment (DS:7979's, as the pass formatted it; 3276:5074's): its offset, its bytes.
    #[serde(skip)] // not fed: set and taken in the walker's pass
    pub pending_cast: Option<missiles::PendingCast>,
    #[serde(skip)] // not fed: set and read in one spell's effects
    pub cast_place: (u16, i16, u16),
    #[serde(default)]
    pub status_own: (u16, Vec<u8>),
    /// DS:7979 (`status_formatted`): the texts formatted for the status line or a message, as the last left them.
    #[serde(default)]
    pub formatted: Formatted,
    /// The faced cell the walker's right button named, for `faced_named` after the walk.
    #[serde(skip)] // not fed: set and taken in the walker's pass
    pub named: Option<u16>,
    /// An item a blow on the player broke, for `item_breaks` after the actors.
    #[serde(skip)] // not fed: set and taken in one pass's actors
    pub broken_item: Option<usize>,
    /// A capture job's person a spell's harm took (`+2B0B0`): its words to come among the step's sounds after this many
    /// (`step_sounds`, `captured_spoken`).
    #[serde(skip)] // not fed: set and taken in one step of a pass
    pub capture_words: Option<usize>,
    /// DS:1AA4 (`artifact_kind`): the kind & 7Fh of the artifact that broke last (`+2AC30`), which `%arc` names, or the
    /// whole kind of the artifact worn last (`+169B4`).
    #[serde(default)]
    pub artifact_broken: u8,
    /// The spells creatures cast on themselves in the pass (`Creatures::self_casts`).
    #[serde(skip)] // not fed: the creatures' turns fill it and the same pass empties it
    pub self_casts: Vec<(u16, usize)>,
    /// MAP2 as the pass's view walked it, when the wilderness's chunks read after it changed it (`Seen::map2`).
    #[serde(skip)] // not fed: set at input_frame's end and taken at the same pass's end
    pub map2_drawn: Option<Option<Vec<u16>>>,
    /// The level's map and floor as the pass's view started, for a pass played live that stops in its middle
    /// (`cells_seen`).
    #[serde(skip)] // not fed: set as a pass's view starts, read where that pass stops
    pub view_cells: Option<Box<[Option<Vec<u16>>; 2]>>,
    /// Where in `drawn` the pass's actors' and missiles' steps began, while they are made (`boxed_before_view`).
    #[serde(skip)] // not fed: set and taken in one pass
    pub steps_from: Option<usize>,
    /// Which flat each enemy woke from: the port's own, for the fix of `flat_back_last_woken`.
    #[serde(default)]
    pub flats_woken: [u8; 8],
    /// The floor under the player: `floor.rs`.
    #[serde(default)]
    pub floor_state: floor::FloorStep,
    /// `fall_held` (DS:E39F): nonzero, the player doesn't fall.
    #[serde(default)]
    pub fall_held: u8,
    /// The view's place as the world's pass began, which it draws from (the presentation's, unmapped): an edit at the
    /// sync point before is in it (Rrecreate D165).
    #[serde(default)]
    pub view_camera: Option<view::Camera>,
    /// `light_radius` and `light_levels` as the view is drawn (the presentation's, unmapped): command_keys sets them
    /// after it (+048FB, +04B84), so a frame is lit as the pass before left them.
    #[serde(default)]
    pub view_light: Option<(u16, Vec<u16>)>,
    /// `dark_colours` as the view is drawn (the presentation's, unmapped): command_keys' light by the hour clears the
    /// fog after it by night (`+22BCC`'s `+234CA`: 70h), so a frame's dark columns and textures are the pass's before.
    #[serde(default)]
    pub view_dark: Option<Vec<u8>>,
    /// The horizon as the view is drawn (the presentation's, unmapped): command_keys' light by the hour makes it
    /// again at a light step after it (`+0027A`), so a frame's horizon is recoloured as the pass before left it.
    #[serde(default)]
    pub view_horizon: Option<outdoors::Horizon>,
    /// `time_of_day` as the view is drawn (the presentation's, unmapped): command_keys' minute (+04BB9, from +0A8EF
    /// at +0A3EB) moves it after the view's drawing (+0D4B4 at +0A356), so the sky's stars and dither are the pass's
    /// before it.
    #[serde(default)]
    pub view_time: Option<u16>,
    /// `near_light_count` and `near_lights` as the view is drawn (the presentation's, unmapped): the pass's `+0E12E`
    /// lists them before the view; a later pass of the tick lists them again.
    #[serde(default)]
    pub view_near_lights: Option<(u16, Vec<u16>)>,
    /// `world_flags2` & 20h as the view's floor half began and whether the sky's task then filled the fog (the
    /// presentation's, unmapped: `planes::Planes::fog`).
    #[serde(default)]
    pub view_fog: Option<(bool, u8)>,
    /// How many of the pass's records (`drawn`) were made as the view's floor half began (after the sky's task) and
    /// as its walls did (after a noon light's): the light tables' reads before each are the ones it is drawn with
    /// (the stairs' read after the view, `+234CA`, is the next pass's). None, the pass drew no view.
    #[serde(default)]
    pub view_drawn: Option<(usize, usize)>,
    /// With a noon light, DS:C3C7 as `+0A33E`'s sky task left it (its fog put on the level's first pass): the colour
    /// it fills the rows above the horizon with (`planes::Planes::fogged_rows`; the presentation's, unmapped).
    #[serde(default)]
    pub view_noon: Option<u8>,
    /// With a noon light, the sight as the view's floor half drew it, before `+0A33E`'s sky task (its light, which
    /// `command_keys` set for the pass after, `+048FB`; on the level's first pass its dark colours too), and whether
    /// that task put the fog on in this pass (FOG.LGT's tables after the floor's half).
    #[serde(default)]
    pub noon_before: Option<(Sight, bool)>,
    /// `world_flags` as the view's floor half draws (after the sky's task; command_keys' `light_by_hour` sets 8000h
    /// later in the pass): the presentation's, unmapped.
    #[serde(default)]
    pub view_world: Option<u16>,
    /// DS:3C89 as the view's floor half draws (the dither its segment holds: command_keys' `light_by_hour` may read
    /// another later in the pass): the presentation's.
    #[serde(default)]
    pub view_dither: Option<u16>,
    /// `moving_walls` as the view walked them (the presentation's, unmapped): `moving_walls_step` (+0A3DA) frees a
    /// wall's place after the view is drawn, so its last frame still shows it at its last light.
    #[serde(default)]
    pub view_walls: Option<Vec<u16>>,
    /// The liquid's animation in the pages, and as the view drew (the presentation's, unmapped).
    #[serde(default)]
    pub liquid_pages: LiquidPages,
    #[serde(default)]
    pub view_liquid_pages: Option<LiquidPages>,
    /// The sky's colours' file and step (DS:3C85, 3C8B) as the view drew (the presentation's, unmapped): the stars'
    /// darkness test (`+0E6E9`) reads them there, before the minute's light (`light_by_hour`'s `+22C81`) steps them.
    #[serde(default)]
    pub view_sky_file: Option<(u16, u16)>,
    /// `liquid_seen` as the pass begins (the presentation's, unmapped): `+0A483` picks the liquid's animation by it
    /// before the view's walk sets it again (+0CAB6); a load sets it.
    #[serde(default)]
    pub view_liquid: Option<u8>,
    /// A status effect's text (`effect_text`, DS:1405, 35 bytes) and its passes left (`effect_text_timer`, DS:1428).
    #[serde(default)]
    pub effect: Effect,
    /// The effect's text this pass drew (+05011): the scene's, unmapped.
    #[serde(default)]
    pub effect_shown: Option<Vec<u8>>,
    /// The hit's cross hatch this pass drew (`+04C03`, F3's third mode): the scene's, unmapped.
    #[serde(default)]
    pub hatched: bool,
    /// The rest's text this pass drew (+15F99): the scene's, unmapped.
    #[serde(default)]
    pub rest_shown: Option<Vec<u8>>,
    /// The fog layer this pass drew (`+05104`), by what it read: the scene's, unmapped.
    #[serde(default)]
    pub fog_drawn: Option<fog::Layer>,
    /// The status this pass showed in its box (`key_s_action`): the scene's, unmapped.
    #[serde(default)]
    pub status_boxed: Option<status::StatusBox>,
    /// Its waits went on past a poll: the box showed while waited on (the scene's, unmapped).
    #[serde(default)]
    pub status_held: bool,
    /// `water_flags` (DS:8848): `world_flags2` as the last pass that went into the water or out of it left it.
    #[serde(default)]
    pub water_flags: u16,
    /// `water_flat` (DS:C942): the flat whose cells become the next one in the water and back out of it; FFh none.
    #[serde(default)]
    pub water_flat: u8,
    /// `boat_place` (DS:43CA): a boat taken's x and y (`boat_enter`, +23710), where input_frame's end puts the view
    /// (+28415); x 0, none.
    #[serde(default)]
    pub boat_place: [u16; 2],
    /// The sounds a spell's harm makes as it runs (a kill's): the port's own, unmapped.
    #[serde(default)]
    pub harm_played: Vec<(u8, u16)>,
    /// The spell list, while it waits: the port's own, unmapped.
    #[serde(default)]
    pub choosing: Option<spells::Choosing>,
    /// Rest's state between passes (`rest_*`).
    #[serde(default)]
    pub resting: rest::Resting,
    /// The status line's text (`status_text`, near: its segment is the data segment's) and the passes it shows
    /// for (`status_timer`; FFFEh and FFFDh until cleared).
    #[serde(default)]
    pub status: Status,
    /// The crime's call to come (`crime_timer`, `crime_call`).
    #[serde(default)]
    pub crime: theft::Crime,
    /// The status line's text this pass drew (command_keys' +00511), if any: the scene's, unmapped.
    #[serde(default)]
    pub status_shown: Option<u16>,
    /// The rest's screens (CAMP OPTIONS, the hours' editor), while they are open: the port's own, unmapped.
    #[serde(default)]
    pub camp: Option<rest::Camp>,
    /// `interface_state` (DS:0D39): its bit 80h, a screen closed over the interface (`logbook_key`, +25767), so
    /// `interface_redraw` in the pass's command keys (+04C83) finds DS:0D39 unlike its copy DS:1011 and draws it
    /// again. Mapped (`interface_flags`); its other bits, the interface's layout, are the drawing's.
    #[serde(default)]
    pub interface: InterfaceFlags,
    /// The screen the pass began in (a screen's tick): the scene's, unmapped.
    #[serde(default)]
    pub began: Modal,
    /// A game was loaded in this pass: world_loop is entered again (the port's own, unmapped).
    #[serde(default)]
    pub loaded: bool,
    /// What the save screen drew this pass, in order: the scene's, unmapped.
    #[serde(default)]
    pub drawn: Vec<drawn::Drawn>,
    /// How many of them were drawn as the pass last read the devices anew (`devices_again`).
    #[serde(default)]
    pub drawn_read: usize,
    /// The retraces the pass waited (`+06BDE`): time, not state, which a live play's next tick waits out (the
    /// port's own, unmapped).
    #[serde(default)]
    pub waited: u16,
    /// A wait's rounds in this pass with the pointer drawn at one place (`round_pointer`): the picture such rounds
    /// held, a drawing's count (the port's own, unmapped).
    #[serde(default)]
    pub pointer_rounds: u16,
    /// The message boxes the pass drew whose waits weren't answered in it (played live: the host's key or click
    /// hadn't come), each a `message` tick's (the port's own, unmapped).
    #[serde(default)]
    pub message_waits: u8,
    /// The gated sync points' sources at each one's last tick (Rrecreate D129): whether a hit the pass reaches
    /// counts. The port's own, unmapped.
    #[serde(default)]
    pub gates: rrc_runtime::Gates,
    /// The player's gauges as `input_frame` drew them this pass (+28268): the scene's, unmapped.
    #[serde(default)]
    pub gauges: [u16; 6],
    /// Whether this tick's pass ran `input_frame` (`gauges` are its): a pass that leaves the world loop at its top
    /// (+0A453, the player dead in the pass before) draws none. The scene's, unmapped.
    #[serde(default)]
    pub gauges_drawn: bool,
    /// The place spell's clicks left as `input_frame` showed them at its end (+28E12): the scene's, unmapped.
    #[serde(default)]
    pub place_clicks: [u16; 2],
    /// The snow's flakes as the pass drew them (`+0E26B`): each place and whether it is a 2 by 2 block.
    #[serde(default)]
    pub flakes: Vec<(u16, u16, bool)>,
    /// The rain's drops as the pass drew them (`+0E1A2`): each place, the top of its streak. The scene's, unmapped.
    #[serde(default)]
    pub raindrops: Vec<(u16, u16)>,
    /// The map's and floor's cells the pass changed from its view's start on (the view's door steps, the
    /// pick taking an item, a click on a door...), with the values the view started with: the scene's,
    /// unmapped.
    #[serde(default)]
    pub seen: Seen,
    /// The keys carried as command_keys drew them this pass (+04D2F, before the pick can give one): the
    /// scene's, unmapped.
    #[serde(default)]
    pub keys_drawn: Vec<u8>,
    /// The records the renderer's lists hold this pass (`+0FE58`, update_actors fills them), as the view
    /// draws them: the scene's, unmapped.
    #[serde(default)]
    pub shown: Vec<Shown>,
    /// What a mod shows in place of the animations' own pictures, and for which pass (`world_frame_count`).
    #[serde(skip)] // not fed: a mod's alone, and no comparison has one on
    pub given: Option<(u16, given::Given)>,
    /// The people's pictures' names (`Level::people_pictures`) as the view drew `shown` with them: a guards' call
    /// later in the pass (the crime's, in the command keys) reads theirs over the citizens' (`+01AF9`) after it.
    /// The scene's; none, the level's.
    #[serde(default)]
    pub shown_people: Option<Vec<String>>,
    /// The renderer's lists of a pass a place was left in: world_loop's loop ended before `clear_pass_tables`, so the
    /// next place's first pass draws them too (before its own, by the records as they are then).
    #[serde(default)]
    pub stale_shown: Vec<Shown>,
    /// The level as this pass's view drew it, when the stairs changed it after (in move_player): its record and
    /// its map, floor and second map (the presentation's). Serialized, so that a feed between the pass and its
    /// drawing (lockstep's, a correction's: the state given through its serialization) keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_drawn: Option<Box<LevelDrawn>>,
    /// The hit's shake.
    pub shake: Shake,
    /// What the view's walks began with this pass (`view::Side`): the scene's, unmapped.
    #[serde(default)]
    pub side_start: view::Side,
    /// `picked`: the record of the flat a click in the view last picked (the view's, copied).
    pub picked: Actor,
    /// `held_items`: creatures holding their cell's item, 8 of their actor, text entry and item.
    pub held_items: Vec<u8>,
    /// `pilfered_cells` (DS:0F88, `clicks::PILFERED` words): the cells a lock was picked at and failed (`+28D9E`), none
    /// (FFFFh) as a level is entered.
    #[serde(default)]
    pub pilfered: Vec<u16>,
    /// `woken_flat`, `drawn_flat_byte`: the map's byte under the flat the last creature woke from, and
    /// under the last flat the view's hook kept it for.
    pub woken_flat: u8,
    pub drawn_flat_byte: u8,
    /// `encounter_taunted` (DS:12AC): 0 as an encounter's creatures are made (`+1A314`), 1 after Jagar Tharn's taunt
    /// shown before them (`+1A339`), which draws their level up to the player's (`+1A3D7`). Its bytes are also a
    /// person's chain and leather cuirasses' counts (`+26ED6`, `people::armour_class`).
    #[serde(default)]
    pub encounter_taunted: u16,
    /// `weather`: each of the 36 places' weather, rolled as a game starts (`+148F3`).
    pub weather: Vec<u8>,
    pub level: Level,
    /// Where the program is (`+0102E`, the game's main): its main menu, the character's creation, or the game
    /// (`+00C66`, world_loop's). The port's own, unmapped: a transplant into the world is in the game.
    #[serde(default)]
    pub stage: Stage,
    /// `menu_return` (the stack's, SS:0C02): where the loop over places comes back to as the game ends (`game_over`):
    /// `FROM_MENU`, the main menu's own call, in a game loaded from it, `FROM_START` in one begun new.
    #[serde(default)]
    pub menu_return: u16,
    /// `place_frames` (the stack's, SS:0BFA, four words): the return addresses of the calls the place the game is in
    /// runs in (`Arena::place_caller`), or zeros and the one that tells, as the port calls it (`Arena::place_called`).
    #[serde(default)]
    pub place_frames: Vec<u16>,
}

/// `menu_return` while the main menu runs (`+01091`'s call of it) and in a game loaded from it, which runs within it.
pub(crate) const FROM_MENU: u16 = 0x1094;
/// `menu_return` in a game begun new (`+010AB`'s call of `+00C66`).
pub(crate) const FROM_START: u16 = 0x10AE;

/// The program's stage, before the world: from power-on, its main menu.
/// `interface_state`'s bits the logic keeps (knowledge/types.toml, `interface_flags`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceFlags {
    /// Bit 80h: the interface is drawn again at the next `interface_redraw` (+04DD6), which clears it.
    pub stale: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// The main menu (`+010C9`): its screen of buttons.
    MainMenu,
    /// A new game's character made (`+13DD8`).
    Creation,
    /// The game (`+00C66`): world_loop and the screens over it.
    #[default]
    Game,
}

/// What the 3D view draws with that the original keeps between passes (M6): how many cells out it reaches
/// (`view_distance`), its light levels (`light_levels`: the darkest drawn, a light behind a face's, out of
/// range), the camera's light's radius (`light_radius`, which command_keys sets each pass: not ported, its
/// light spell's), the colours of the dark and of the ceiling's fill (`dark_colours`).
/// A screen open over the world: the command keys opened it, and the original waits in it for a click
/// (`wait_for_click`, ACD.EXE+16F91).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Modal {
    /// None: the world's own pass.
    #[default]
    World,
    /// `game_menu` (ACD.EXE+2542A), from Esc.
    GameMenu,
    /// The game menu's save screen (`save_screen`, ACD.EXE+25FD2): it waits at its own sync points too.
    Save,
    /// The character sheet (`character_sheet`, ACD.EXE+254DE): its screens of buttons' waits (`button_wait`).
    Sheet,
    /// The automap (`automap`, ACD.EXE+02CFE): its loop's wait (`automap_wait`).
    Automap,
    /// The logbook (`logbook_key`, ACD.EXE+256C3): its wait (`logbook_wait`).
    Logbook,
    /// The rest's screens (`rest`, ACD.EXE+15B8E): the choice box's wait (`choice_wait`), the hours' editor's.
    Camp,
    /// The spell list in the bar's panel (`spell_choose`, ACD.EXE+2A2FB): its wait (`list_wait`).
    Spells,
    /// The game menu's DROP TO DOS (`menu_drop_to_dos`, ACD.EXE+259FB): its choice box's wait (`choice_wait`).
    Dropping,
    /// A service's screens (`equipment_menu`, ACD.EXE+20DCE): MENU OPTIONS' wait (`choice_wait`).
    Store,
    /// A new level's attributes' screen (`+12974`): its buttons' wait (`button_wait`).
    LevelUp,
    /// A body's items' list (`+24E2F`'s `+17070`): its wait (`list_wait`).
    Loot,
    /// The tavern's screens (`tavern_menu`, ACD.EXE+1D27C): a job's offer and MENU OPTIONS (`choice_wait`).
    Tavern,
    /// The temple's screens (`temple_menu`, ACD.EXE+1DB98).
    Temple,
    /// The mages' guild's screens (`guild_menu`, ACD.EXE+1C07E).
    Guild,
    /// A citizen's talk (`npc_click`, ACD.EXE+1F70E): ASK ABOUT ? (`choice_wait`).
    Talk,
    /// The main quest's favour asked (`+1F1A3`): its Y or N (`choice_wait`).
    Quest,
    /// The palace's ruler's jobs (`+1A85E` at a palace): its question's and the offer's choice boxes
    /// (`choice_wait`).
    Ruler,
    /// The world map (`world_map`, ACD.EXE+26F70) and a province's map in it: their loops' wait (`region_wait`).
    WorldMap,
    /// A riddle's answer (`+29852`, from `+00550` in the command keys): its text editor's waits.
    Riddle,
}

/// The world's pass where a screen stopped it, for the rest of it when the screen closes: the cells as its
/// view began (the scene's `seen`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Rest {
    pub map: Option<Vec<u16>>,
    pub floor: Option<Vec<u16>>,
    /// The screen was opened by the view's pick (a service's): the pass goes on after it.
    #[serde(default)]
    pub after_pick: bool,
    /// The screen was a new level's, in the game's minute: the minute and the pass go on after it.
    #[serde(default)]
    pub after_level_up: bool,
    /// The screen was the world map an exit wall opened (`+04563`): the pass goes on after the exit.
    #[serde(default)]
    pub after_exit: bool,
    /// The screen was a bar button's (`click_bar`, the mouse zones' last act): the pass goes on as after the exit, but
    /// the zones' pointer came before the screen, and nothing draws it again in the pass.
    #[serde(default)]
    pub from_bar: bool,
    /// Where `input_frame` stopped for it.
    #[serde(default)]
    pub paused: Option<movement::Paused>,
    /// The screen was a riddle's editor, in `+00550`: the command keys go on after the message.
    #[serde(default)]
    pub after_message: bool,
    /// The step's further walks into the way out (`Walker::leaves_after`), each the world map again, where `collide` put
    /// the player after them, and the place they are of (a journey on a map leaves it).
    #[serde(default)]
    pub leaves: Option<(u8, (u16, u16), (u8, u8))>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Sight {
    pub distance: u16,
    pub light_levels: Vec<u16>,
    pub light_radius: u16,
    /// `camera_light`: the camera's light's x and y (DS:C3DE), `moved_position`'s at the pass's top (+0A2EF).
    #[serde(default)]
    pub camera: [u16; 2],
    /// `near_light_count`: the lights the view takes, the camera's first (DS:C3DC).
    #[serde(default)]
    pub near_light_count: u16,
    /// `near_lights`: those after the camera's, x, y and radius: the level's near the camera at `+0E12E`.
    #[serde(default)]
    pub near_lights: Vec<u16>,
    /// `light_block`: the camera's 512-unit block when they were taken (DS:C8ED).
    #[serde(default)]
    pub light_block: u16,
    /// `light_reach`: how near a level's light is taken (DS:C396).
    #[serde(default)]
    pub light_reach: u16,
    pub dark: Vec<u8>,
    /// `liquid_seen`: the liquid the view's walks last passed over (0 the first, 1 the second, 2 another).
    pub liquid: u8,
}

/// The liquid's animation in the EMS pages (DS:C8F2's contexts), which the floor's half draws as its background
/// (`+0DEA8`): the file `+0DFDB` read last (DS:CD00: DS:BA17's `waterani.rci`, DS:BA24's `lavaani.rci`; FFFFh, none
/// named, so the next read reads) and the light step `+002F2` recoloured it at (through DS:CCC2's tables; none, as
/// read). The presentation's, unmapped.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LiquidPages {
    pub read: u16,
    pub step: Option<u16>,
}

impl Default for LiquidPages {
    fn default() -> Self {
        LiquidPages { read: 0xFFFF, step: None }
    }
}

/// DS:BA17, the water's animation's name (`waterani.rci`); DS:BA24, the lava's (`lavaani.rci`).
pub const WATER_FILE: u16 = 0xBA17;
pub const LAVA_FILE: u16 = 0xBA24;

/// The planes' tables as `+0DA8E` builds them (the floor's at DS:CD82, the ceiling's at DS:CD7E, `+0DB78`): from the
/// height, the angle and the walls' height then (`+0DB78`'s: a level's load builds them with the 100 world_loop's
/// entry set, before its INF gives the level's own, so a building's first frame has a ceiling cast for walls of 100).
/// A pass draws the view (+0A325, +0A356) before it moves the player (+0A3B3), so a frame's floor and ceiling are cast
/// from the tables as the passes before it left them; a climb out of a chasm builds them at the raised height and
/// leaves them so as it puts the eye back at 60 (+0F9A5). Built by a turn (+28954),
/// `input_frame`'s end while due (DS:127C: levitating, +282C4), a climb, a fall (+0FAD6), a level's load (+0A523) and a
/// save's (+0AA54). An eye put elsewhere without them (a jump, questgrovepiece's tick 22) draws the next frame's planes
/// from them as they were. The presentation's, unmapped: a transplant gives their memory, and what it was built at is
/// found from it (`planes::Planes::held_build`), else the camera's are taken.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tables {
    /// The height, the angle and the walls' height they were last built at.
    pub built: Option<(i16, u16, u16)>,
    /// As the pass began, which its view is drawn from.
    pub drawn: Option<(i16, u16, u16)>,
    /// The view's bottom (`view_rect`'s) less `bob_height` as they were built, and as the pass began: the floor's
    /// build writes rows 2 to it and 2 more, the ceiling's to it and 3 more (at most 102); a later build at another
    /// bob leaves the rows past its own.
    #[serde(default)]
    pub built_rows: Option<i16>,
    #[serde(default)]
    pub drawn_rows: Option<i16>,
    /// Each build since the view was last drawn (`planes::Build`), and those before this pass's view: their rows stay
    /// in the tables' memory past a later build's (the presentation's).
    #[serde(default)]
    pub builds: Vec<planes::Build>,
    #[serde(default)]
    pub drawn_builds: Vec<planes::Build>,
    /// The blocks a level's load allocated among them (`+0A561`: hooks `planes_floor_memory` and
    /// `planes_ceiling_memory`, the heap's memory there, which their rows past a build keep): the builds before it, and
    /// the floor's and the ceiling's bytes.
    #[serde(default)]
    pub allocated: Option<(usize, Vec<u8>, Vec<u8>)>,
    #[serde(default)]
    pub drawn_allocated: Option<(usize, Vec<u8>, Vec<u8>)>,
    /// DS:127C set: `input_frame`'s end builds them.
    pub due: bool,
}

impl Tables {
    /// `+0DA8E`: not with `world_flags` & 4000h, nor at a height (100 more with `world_flags` & 40h) at or below 0.
    pub fn build(&mut self, world: u16, z: i16, angle: u16, walls: u16, rows: i16) {
        if world & 0x4000 != 0 {
            return;
        }
        let height = if world & 0x40 != 0 { z.wrapping_add(100) } else { z };
        if height > 0 {
            self.built = Some((z, angle, walls));
            self.built_rows = Some(rows);
            self.builds.push((z, angle, walls, rows));
        }
    }
}

/// The cell's message (`message_timer`, `message_text`, `message_height`, `message_cell`): the passes it
/// shows for, where its text is among the level's texts, its height, and the cell it was found in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub timer: u8,
    pub text: u16,
    pub height: u16,
    pub cell: u16,
}

/// A status effect's text (`+2EDD2`) and the passes it shows for (`+05011`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    pub text: Vec<u8>,
    pub timer: u8,
}

/// Whether the pass counts for the texts shown so many passes to be read: each, but where a live play goes through them
/// faster than the PC it plays as (Rrecreate D279).
fn texts_count(tick: &Tick) -> bool {
    tick.inputs.given(live::TEXTS_STAY) != Some(&[1])
}

/// The status line's text and its timer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub text: u16,
    pub timer: u16,
    /// `status_text_segment` (DS:061C): the text's segment, which every writer of the text puts there, the data
    /// segment as it runs (3BA0h + 118h); a save holds it.
    #[serde(default)]
    pub segment: u16,
}

impl Status {
    /// A status text shown for `timer` passes: the text, its timer and its segment, the data segment's, as each
    /// writer puts them (`+29706`, `+29719`, `+2972C`, key_p's, input_frame's...).
    pub(crate) fn shown(text: u16, timer: u16) -> Status {
        Status { text, timer, segment: crate::spells::DATA_SEGMENT }
    }
}

/// The game menu's settings (`detail`, `music_volume`, `sound_volume`): the view's detail, which command_keys
/// makes the view's distance each pass, and the volumes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub detail: u16,
    pub music_volume: u8,
    pub sound_volume: u8,
}

/// The liquids' animations' first EMS page (DS:C8F2; nothing writes it): negative, none.
const WATER_PAGE: u32 = 0x482F2;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Flags {
    /// world_flags: 0x80 leaves the world loop.
    pub world: u16,
    /// world_flags2: 0x400, one wait for the timer a pass instead of two.
    pub world2: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub position: Position,
    /// 0..511: 0 south, 128 west, 256 north, 384 east.
    pub angle: u16,
    /// `player_record` (DS:01A4): the player as the creatures are; its race 7 the Argonians, its flags
    /// 0x40 no walking or turning.
    pub record: Creature,
    /// `player_flags`.
    pub flags: u16,
    /// `player_cell`: the player's cell as an offset in the map's segment.
    pub cell: u16,
    /// `week_bonus`: added to the chance to hit an NPC; cleared each week.
    pub week_bonus: u16,
    /// `player_gold` (DS:05C2): the gold carried.
    #[serde(default)]
    pub gold: u32,
    /// `player_state`: 0x20, no fatigue.
    pub state: u16,
    /// `player_keys`: the keys carried, C5h an empty slot.
    pub keys: Vec<u8>,
}

/// 128 units a cell; x grows west, y south; z is the height (60 standing).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub x: u16,
    pub z: i16,
    pub y: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Actor {
    pub x: u16,
    pub z: i16,
    pub y: u16,
    /// +6: what letting it go lets go of too (`+0E0F5`), and where moving it moves too (`+0C2BF`).
    pub linked: u16,
    /// Its speed (from its record's attribute 4) and heading, 0..511.
    pub speed: u16,
    pub angle: u16,
    /// 0xC5: dead.
    pub state: u8,
    pub frame: u8,
    pub look: u8,
    /// 0x4000: not in use.
    pub flags: u16,
    /// Its pictures' first EMS page, Ãƒâ€” 2 (+11h; a creature's 34h: `+25DEF`).
    pub picture: u8,
    /// Its record's offset in the creature data.
    pub data: u16,
    /// Moved aside on the screen (+14h), and its pictures' scale, Ãƒâ€” /256 (+16h, its kind's: `+25D1C`).
    pub lateral: i16,
    pub scale: u16,
    /// Nonzero once its death's sound played.
    pub death_sound: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Creature {
    pub seed: u32,
    pub race: u8,
    pub class: u8,
    pub level: u8,
    /// A monster's bite: damage_low + a word % (damage_high - damage_low).
    pub damage_low: u8,
    pub damage_high: u8,
    pub attributes: [u8; 8],
    pub base_attributes: [u8; 8],
    pub damage_bonus: i16,
    pub defence: i16,
    pub to_hit: i16,
    /// +4Bh: the agility's (less 80h, as `defence`), which the sheet's armour ratings take (`+19059`).
    #[serde(default)]
    pub armour_agility: i16,
    pub fight_bonus: i16,
    /// +53h: the endurance's bonus to health ((endurance - 74h) / 19h), which resting's recovery takes.
    #[serde(default)]
    pub health_bonus: i16,
    /// What `record_derive` (+14F61) sets that the sheet shows (the port's own, unmapped): +3Bh twice the
    /// strength (Max Kilos), +43h the willpower's (80h less it: Magic Def), +4Fh the endurance's (as +53h: the
    /// sheet's Health), +55h the personality's (less 80h: Charisma).
    #[serde(default)]
    pub carry_most: u16,
    #[serde(default)]
    pub magic_defence: i16,
    #[serde(default)]
    pub health_shown: i16,
    #[serde(default)]
    pub charisma: i16,
    /// The rest of what `record_derive` sets, which nothing the port has reads but a save holds: +3Dh the most
    /// spell points again, +3Fh the intelligence less 80h, +45h the willpower less 80h shifted right (unsigned),
    /// +4Dh (10Ch less the speed) / 19h, +51h twice the endurance, +64h `magic_defence`'s low byte (element 4's
    /// chance, which `+26C29` sets after from its third table, and the attributes' screen to its percent), and +5Fh
    /// and +6Ah, sums of two attributes in a byte over 200h and 400h, 0 for every record.
    #[serde(default)]
    pub magic_derived: u16,
    #[serde(default)]
    pub intelligence_bonus: i16,
    #[serde(default)]
    pub willpower_half: u16,
    #[serde(default)]
    pub speed_factor: i16,
    #[serde(default)]
    pub endurance_double: u16,
    #[serde(default)]
    pub willpower_endurance: u8,
    #[serde(default)]
    pub magic_defence_low: u8,
    #[serde(default)]
    pub strength_intelligence: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub stamina: u16,
    /// Below a percentage roll, poison and disease take.
    pub resistance: u8,
    /// Spell points, and their most (the bar's third gauge, +290E7).
    pub magic: u16,
    pub max_magic: u16,
    pub items: Vec<Item>,
    /// +407h: the gold a body gives (`+24A78`).
    #[serde(default)]
    pub gold: u16,
    /// Its spells, for a monster that casts: how many, and their numbers (+367h).
    pub spells: u8,
    #[serde(default)]
    pub spell_list: SpellList,
    pub experience: u32,
    /// 0x40: no walking or turning (the player); 0x1000: a monster.
    pub flags: u16,
    /// The share of the walk the load takes, of 256.
    pub encumbrance: u8,
    pub flags2: u16,
    /// A shield spell's points, which take blows first.
    pub shield: u16,
}

/// A creature's spells' list (+367h, 160 bytes: a record made is all zeros).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SpellList(pub Vec<u8>);

impl Default for SpellList {
    fn default() -> Self {
        SpellList(vec![0; 160])
    }
}

/// An inventory slot: flags 0x40 in use, 0x80 equipped.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub kind: u8,
    /// +1: a potion's count less one.
    #[serde(default)]
    pub count: u16,
    /// +3: a weapon's hands (not 1, two-handed: it takes off the shield, +18F91).
    #[serde(default)]
    pub hands: u8,
    pub low: u8,
    pub high: u8,
    pub condition: u16,
    /// +8: the condition's most; +0Ah: the price (what selling it is worth, `store_sell`).
    #[serde(default)]
    pub max_condition: u16,
    #[serde(default)]
    pub price: u32,
    pub flags: u8,
    /// +0Fh: a magic item's effect (FFh none); +11h, the amount it changes; +12h, the attribute it changes (FFh
    /// none: with +11h C1h, `player_flags` | 1000h).
    #[serde(default)]
    pub magic: u8,
    pub material: u8,
    #[serde(default)]
    pub magic_amount: u8,
    #[serde(default)]
    pub magic_attribute: u8,
}

impl Item {
    /// An item's 19 bytes as the original has them (types.toml's `item`).
    pub(crate) fn from_record(b: &[u8]) -> Item {
        Item {
            kind: b[0],
            count: u16::from_le_bytes([b[1], b[2]]),
            hands: b[3],
            low: b[4],
            high: b[5],
            condition: u16::from_le_bytes([b[6], b[7]]),
            max_condition: u16::from_le_bytes([b[8], b[9]]),
            price: u32::from_le_bytes([b[10], b[11], b[12], b[13]]),
            flags: b[14],
            magic: b[15],
            material: b[16],
            magic_amount: b[17],
            magic_attribute: b[18],
        }
    }

    /// Its 19 bytes as the original has them (`from_record`'s).
    pub(crate) fn to_record(&self) -> [u8; 19] {
        let mut b = [0u8; 19];
        b[0] = self.kind;
        b[1..3].copy_from_slice(&self.count.to_le_bytes());
        b[3] = self.hands;
        b[4] = self.low;
        b[5] = self.high;
        b[6..8].copy_from_slice(&self.condition.to_le_bytes());
        b[8..10].copy_from_slice(&self.max_condition.to_le_bytes());
        b[10..14].copy_from_slice(&self.price.to_le_bytes());
        b[14] = self.flags;
        b[15] = self.magic;
        b[16] = self.material;
        b[17] = self.magic_amount;
        b[18] = self.magic_attribute;
        b
    }
}

/// The intro's song (DS:4D7A).
const INTRO_SONG: u16 = 0x4D7A;

/// The music's choice (ACD.EXE+22E35) and the song playing (+239F6).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Music {
    /// The level it was chosen for, and the track ('1' to '5').
    pub level: u8,
    pub track: u8,
    /// Nonzero: a new level keeps the track.
    pub fixed: u8,
    /// The song +239F6 started last: its name's offset in DS (`song_playing`, DS:0D56).
    #[serde(default)]
    pub playing: u16,
    /// Nonzero: +239F6 starts no other song (`song_hold`, DS:430E).
    #[serde(default)]
    pub hold: u8,
    /// Nonzero: a cinematic (`+1ED9D`) neither stops nor starts a song (`cinematic_song_kept`, DS:803C).
    #[serde(default)]
    pub cinematic_kept: u8,
}

/// `song_playing` (DS:0D56) and `song_hold` (DS:430E).
const SONG_PLAYING: u16 = 0x0D56;
const SONG_HOLD: u16 = 0x430E;
/// `cinematic_song_kept` (DS:803C).
const CINEMATIC_SONG_KEPT: u16 = 0x803C;
/// The dungeon's song (DS:427E), its track's digit at +7 (DS:4285: `music_track`).
const DUNGEON_SONG: u16 = 0x427E;
/// The song that holds the others off for 30 (+23A0B: DS:4272).
const HOLDING_SONG: u16 = 0x4272;

/// update_actors' counts of the actors in use (DS:0FF7 to 0FFB).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Counts {
    /// NPC actors in use.
    pub npcs: u16,
    /// Enemy actors in use.
    pub enemies_in_use: u16,
    /// Enemy actors in use, alive and not gone.
    pub enemies: u16,
}

/// A level as a view drew it: its record, its map, floor and second map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelDrawn {
    pub level: Level,
    pub map: Option<Vec<u16>>,
    pub floor: Option<Vec<u16>>,
    pub map2: Option<Vec<u16>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub header: Vec<u8>,
    pub file_name: Vec<u8>,
    /// DS:C37F: the MIF enter_level was given (a town's `#`, which level_load doesn't load), 13 bytes.
    #[serde(default)]
    pub mif: Vec<u8>,
    /// DS:E39E: a level changed by an exit wall (no exit wall works again while it is set).
    #[serde(default)]
    pub changed: u8,
    /// DS:E8C2: the map offset of the last door cell `cell_shape` met building a collision grid (`+0FC48`): the door
    /// a creature walking into a shut door's stamp opens (`+0F6F6`).
    #[serde(default)]
    pub door_met: u16,
    /// `inf_name` (DS:C2B5, 13 bytes): the INF read_inf read last, its name through its NUL over an older one's.
    #[serde(default)]
    pub inf: Vec<u8>,
    /// `door_sounds`: the sound a door plays as it opens, by its kind (its cell's low byte >> 6); as it shuts
    /// (`door_shut_sounds`) and as it goes its way out of reach (`door_moving_sounds`).
    #[serde(default)]
    pub door_sounds: Vec<u8>,
    #[serde(default)]
    pub door_shut_sounds: Vec<u8>,
    #[serde(default)]
    pub door_moving_sounds: Vec<u8>,
    /// `flat_base`: the level's flats start at this record of `flats`.
    pub flat_base: u16,
    /// `flat_frames` (DS:CA97, 158): each flat's frames by its number, as `+0BED8` read them for the flats it loaded.
    #[serde(default)]
    pub flat_frames: FlatFrames,
    /// The port's own: the flats of `flat_frames` whose file isn't there (a creature's), where the original keeps what
    /// the heap held (`flat_file_frames`) and the port 0; `mapping.toml` leaves them out of the comparison.
    #[serde(default)]
    pub flats_without_file: std::collections::BTreeSet<u8>,
    /// `flat_records`: 5 bytes a flat; +3 bit 0, solid.
    pub flats: Vec<u8>,
    /// `gone_state`: an actor whose state is this plus `flat_base` is gone.
    pub gone_state: u8,
    /// `peaceful`: nonzero, no fatigue and no creatures acting.
    pub peaceful: u8,
    /// `location_kind`: 2 in the start dungeon.
    pub location_kind: u8,
    /// `level_number`: the dungeon's level.
    pub number: u8,
    /// `floor_limit`: floor cells from this on are water or lava.
    pub floor_limit: u16,
    /// `ambient_sound`: 0 and up, the level has one.
    pub ambient_sound: i8,
    /// `corpses_vanish`: nonzero, dead monsters are taken out.
    pub corpses_vanish: u8,
    /// `kind_scale` (DS:0DBE) and `kind_colours` (DS:0F74): the pictures' scale and the light tables' colours of
    /// the creatures last made (`+1A62E`; 0 for people), which their placing reads at once; a save holds them.
    #[serde(default)]
    pub kind_scale: u16,
    #[serde(default)]
    pub kind_colours: [u8; 2],
    /// `view_rect`: the 3D view's x0, y0, x1, y1 (the drawing clip while move_player runs).
    pub view_rect: Vec<u16>,
    /// Walls that change the level, and walls that act when faced.
    pub exit_walls: Vec<u8>,
    pub special_walls: Vec<u8>,
    /// `inf_sound_numbers` (DS:C867, 64): the INF's `@SOUND` lines by their numbers, each its place among them (`+0EDF1`).
    #[serde(default)]
    pub sound_numbers: Vec<u8>,
    /// `level_flat_kinds`: flat numbers with a role (1: an item on a cell with a text, 2: `gone_state`).
    pub flat_kinds: Vec<u8>,
    /// `level_creature_flats`: the creature flats; a flat's index + 1 is the creature it wakes as.
    pub creature_flats: Vec<u8>,
    /// `level_texts`: `text_count` of a cell (x, y; FFFFh taken) and its text in the level's INF.
    pub texts: Vec<u16>,
    pub text_count: u8,
    /// `level_locks`: 3 bytes a lock, a door's cell (x, y; FFFFh once opened) and the key it takes, for
    /// `lock_count` of them.
    pub locks: Vec<u8>,
    pub lock_count: u8,
    /// `keeper_flat` (DS:C943, the INF's flat kind 15): a building's keeper (`+1F62F`), the wilderness's tents.
    #[serde(default)]
    pub keeper_flat: u8,
    /// `town_flat_kinds` (DS:C944): the INF's flat kinds 16 to 31; a town means to clear its flats of kinds 17 to 20
    /// and 29 in the snow (`+11EE9`, quirk `snow_flats_read_past_the_map`).
    #[serde(default)]
    pub town_flat_kinds: Vec<u8>,
    /// `level_targets` (DS:C6E5): 64 cells (x, y) a MIF's TARG gives, `target_count` (DS:C765) of them.
    #[serde(default)]
    pub targets: Vec<u16>,
    #[serde(default)]
    pub target_count: u8,
    /// `locks_held`: nonzero, a door with a lock stays shut.
    pub locks_held: u8,
    /// `texts_offset`: where the level's texts start in their EMS page.
    pub texts_offset: u16,
    /// The planes' tables (the presentation's, unmapped).
    #[serde(default)]
    pub tables: Tables,
    /// `top_texture` (DS:CD06): the INF's `*TOP` number (+0F021), the texture of a chasm's cap seen from under the
    /// floor (+0D17F) and of a wall's top seen from above (+0CBEC).
    #[serde(default)]
    pub top_texture: u16,
    /// `level_text_place` (DS:7C60): where the last text `+006BE` placed starts in the texts' EMS page.
    #[serde(default)]
    pub text_place: u16,
    /// `cell_text_entry` (DS:3D44): the entry of `level_texts` `+00628` was left at (DS:C766 + 4 an entry).
    #[serde(default)]
    pub text_entry: u16,
    /// `level_light_count`: the level's lights (DS:BC90), which the view's light takes those near the camera
    /// of (+0E12E).
    pub light_count: u16,
    /// `level_lights`: x, y and radius each: the MIF's LITE, or from the map (+0081A).
    #[serde(default)]
    pub lights: Vec<u16>,
    /// `wall_height`: the walls' height (their top at its negative).
    pub wall_height: u16,
    /// Raised platforms' heights (`box_heights`), and their caps' and sides' textures (`box_caps`,
    /// `box_sides`), as the INF loader sets them.
    pub box_heights: Vec<u16>,
    pub box_caps: Vec<u8>,
    pub box_sides: Vec<u8>,
    /// The chasms' walls' textures (`chasm_walls`: the INF's `*DRYCHASM`, `*WETCHASM`, `*LAVACHASM`).
    pub chasm_walls: Vec<u8>,
    /// `noon_light`: nonzero, the light noon's whatever the hour and no ceiling drawn (the INF's `*CEILING`).
    pub noon_light: u8,
    /// `ceiling_texture`: the ceiling's texture's segment in the page frame, set at the start (`+21F34`: the frame's
    /// first) and by an INF's `*CEILING` alone (quirk `ceiling_texture_kept_past_its_level`).
    pub ceiling_texture: u16,
    /// The people's pictures' names (`+26C83`, DS:1044's) `+01AF9` read into the pages from 34h, over the citizens'
    /// men's: the presentation's, unmapped (a transplant after them has the citizens'). None, the citizens'
    /// (`+017F9`) or a monster's (`+01A5C`).
    #[serde(default)]
    pub people_pictures: Vec<String>,
    /// Whether `people_pictures` is the port's own: set or cleared by the port since a transplant.
    #[serde(default)]
    pub people_own: bool,
    /// The monsters' kind whose pictures the pages hold: the race `+1A452` named and `+25CA0` loaded for (with no
    /// enemies in use, the first made, `wake::made`; at a game load the first not gone, `creature_class`), which
    /// every monster's actor draws from (its +11h, `+0C1A7`) whatever its record's race says now: the
    /// presentation's, unmapped. None after a transplant, until a pass with a monster in use takes the first's.
    #[serde(default)]
    pub creature_kind: Option<u8>,
    /// Whether the citizens' pictures were read (`+017F9`) over a monster's awake (quirk
    /// `load_citizens_over_guards`: a game loaded): the pages' (the presentation's, unmapped), until a monster's are
    /// read again. None known after a transplant.
    #[serde(default)]
    pub citizens_over: bool,
    /// The riddle `+0073A` parsed last (`riddle_text` to `riddle_wrong_lock`, DS:7C5E to DS:7C6A).
    #[serde(default)]
    pub riddle: texts::Riddle,
    /// The texts' bytes `+0073A` made 0 (offsets in them, each before a riddle's `` ` ``), until the texts are read
    /// again; none known after a transplant (`texts::level_zeros`).
    #[serde(default)]
    pub text_zeros: Option<Vec<u16>>,
    /// DS:1044 as a transplant found it (`[[carry]]` `level.people_carried`): the names `+26C83` left there for
    /// `+01AF9`, unless something has written the shared buffer since.
    #[serde(default)]
    pub people_carried: Vec<u8>,
    /// `level_map_segment`: the segment DOS gave the level's map (`[[carry]]`), as each allocation of it sets it
    /// (`Arena::map_block`). Quirk `person_portrait_roll_in_map` writes where DS:91EE of the creatures' segment falls
    /// in it.
    #[serde(default)]
    pub map_segment: u16,
}

impl Arena {
    /// The creatures' part of the state (`creatures.rs`), the view at `view`, and the pass's lists.
    pub(crate) fn creatures_seen<'a>(
        &'a mut self,
        view: (u16, u16),
        listed: &'a mut Vec<creatures::Listing>,
        played: &'a mut Vec<(u8, u16)>,
    ) -> creatures::Creatures<'a> {
        let m = &self.movement;
        let still = (m.mouse_mover == 0x77E || m.speed == 0 || m.buttons & 1 == 0)
            && m.input_flags & 0x10 == 0
            && self.player.record.flags2 & 1 == 0;
        let wild_peopled = self.flags.world2 & 0x200 != 0 && self.wild_peopled();
        creatures::Creatures {
            actors: &mut self.actors,
            actor_cells: &mut self.actor_cells,
            creatures: self.creatures.as_deref_mut().unwrap_or(&mut []),
            hit_effects: &mut self.hit_effects,
            player: &mut self.player,
            counts: &mut self.counts,
            creature_near: &mut self.creature_near,
            attack_cooldown: &mut self.weapon.attack_cooldown,
            random: &mut self.random,
            map: self.map.as_deref_mut().unwrap_or(&mut []),
            floor: self.floor.as_deref().unwrap_or(&[]),
            level: &mut self.level,
            flags: &mut self.flags,
            held_items: &mut self.held_items,
            woken_flat: self.woken_flat,
            flats_woken: &self.flats_woken,
            frames: self.clock.frames,
            view,
            listed,
            shake: &mut self.shake,
            played,
            spells: &mut self.spells,
            missiles: &mut self.missiles,
            saved: &mut self.saved,
            effect: &mut self.effect,
            interface_stale: &mut self.interface.stale,
            broken: &mut self.broken_item,
            page_there: &mut self.creating.page_there,
            self_casts: &mut self.self_casts,
            missile_hit: &mut self.missile_hit,
            still,
            wild_peopled,
        }
    }
}

impl Level {
    /// What the planes' tables' builds count their rows from: the view's bottom (`view_rect`'s) less `bob`
    /// (`bob_height`).
    pub(crate) fn table_rows(&self, bob: u16) -> i16 {
        self.view_rect.get(3).copied().unwrap_or(0).wrapping_sub(bob) as i16
    }

    /// What the level's INF is found by: its name as read_inf copied it (DS:C2B5), else its MIF's.
    pub(crate) fn inf_key(&self) -> &[u8] {
        let inf = to_nul(&self.inf);
        if inf.is_empty() { self.mif_name() } else { inf }
    }

    /// The MIF enter_level was given (DS:C37F, to its NUL), else the location's (`level_file_name`).
    pub(crate) fn mif_name(&self) -> &[u8] {
        let mif = to_nul(&self.mif);
        if mif.is_empty() { to_nul(&self.file_name) } else { mif }
    }

    /// enter_level's `+09CA4`: `name` into DS:C37F to its NUL, the bytes past it as they were.
    pub(crate) fn set_mif(&mut self, name: &[u8]) {
        let name = to_nul(name);
        self.mif.resize(self.mif.len().max(13), 0);
        let n = name.len().min(12);
        self.mif[..n].copy_from_slice(&name[..n]);
        self.mif[n] = 0;
    }
}

/// The bytes before the first NUL.
pub(crate) fn to_nul(bytes: &[u8]) -> &[u8] {
    &bytes[..bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len())]
}

impl Arena {
    /// The 3D view's part in the game: world_loop's walks of the cells (`+0D4B4`'s for the floor's half,
    /// then the walls', +0A367), walked as the view walks them but unpainted (`view::Found`). The floor's
    /// walk's wakes (they take creatures' flats off the map the walls' walk then sees), then the walls' walk's
    /// door steps, wakes, picks, the renderer's writes to the records it draws, the faced cell and the door
    /// found; then the camera cell's text (`+0D39B`).
    fn view_walks(&mut self, view: (u16, u16), tick: &Tick) {
        self.view_time = Some(self.clock.time_of_day);
        // +0D4FA, outdoors and not under a ceiling of flats (40h): DS:CD1A's task, the sky's and the fog's.
        let before = self.flags.world2 & 0x20 != 0;
        let task = if self.flags.world & 0x40 == 0 && self.flags.world & 4 != 0 { self.sky_task() } else { 2 };
        self.view_fog = Some((before, task));
        self.view_world = Some(self.flags.world);
        self.view_dither = Some(self.town.sky_dither);
        let floor_at = self.drawn.len();
        // +0A337: with a noon light (the INF's *CEILING), DS:CD1A's task again after the floor's half, indoors too
        // (`+23441`: fogged), and no ceiling's half.
        self.view_noon = None;
        self.noon_before = None;
        let mut noon_colour = false;
        if self.level.noon_light != 0 {
            let before = (self.sight.clone(), self.level.noon_light & 0x80 == 0);
            self.sky_task();
            self.view_noon = self.sight.dark.get(1).copied();
            noon_colour = before.1 && self.level.noon_light & 0x80 != 0;
            self.noon_before = Some(before);
        }
        self.view_drawn = Some((floor_at, self.drawn.len()));
        // The light the walls and the floor's rows are drawn with: the sky task's fog sets it before them.
        self.view_light = Some((self.sight.light_radius, self.sight.light_levels.clone()));
        self.view_dark = Some(self.sight.dark.clone());
        self.view_horizon = Some(self.town.horizon.clone());
        self.view_near_lights = Some((self.sight.near_light_count, self.sight.near_lights.clone()));
        self.view_liquid_pages = Some(self.liquid_pages);
        self.view_sky_file = Some((self.town.sky_file, self.town.sky_step));
        let camera = view::Camera {
            x: view.0 as i16,
            z: self.player.position.z,
            y: view.1 as i16,
            angle: self.player.angle,
        };
        let world = self.flags.world;
        self.side_start = self.view.side();
        // As +0D4B4 runs it for the floor's half (`planes::floor_half`), with the camera on or over the floor: outdoors
        // too (+0D531: only `world_flags` & 4000h skips it), where its pits' sides (a shore's) set `face_steps`.
        let mut floor_picks = Vec::new();
        if world & 0x4040 == 0 {
            let (found, _, _) = self.walk(camera, false);
            self.wake(&found.wakes, view, tick);
            // The noon light's task comes after these: the fog's colour is DS:1044's last.
            if noon_colour {
                self.texts_made(&outdoors::FOG_COLOUR);
            }
            // Its picks (a raised flat's: the boat's), before the walls' walk's.
            floor_picks.clone_from(&found.picks);
            // Its faces found under the mouse too: the walls' walk clears the faced cell and the door's
            // columns, not the door's cell.
            (self.view.faced, self.view.door) = (found.faced, found.door.to_vec());
            // DS:D7DE's +0Eh is one place: the walls' walk goes on from the last animated flat this one drew (under
            // the floor, its quarter of the walk has the walls and the flats, `Walk::floor`).
            self.view.flat_look = found.flat_look;
        }
        let (found, doors, door_sounds) = self.walk(camera, true);
        if let Some(map) = self.map.as_deref_mut() {
            for (at, hi) in doors {
                if let Some(cell) = map.get_mut(usize::from(at >> 1)) {
                    *cell = (*cell & 0xFF) | (u16::from(hi) << 8);
                }
            }
        }
        // The door steps' sounds (play_sound): the door's kind's (its cell's low byte >> 6), at its cell.
        for (shut, at) in door_sounds {
            let kind = usize::from(
                self.map
                    .as_deref()
                    .and_then(|m| m.get(usize::from(at >> 1)))
                    .map_or(0, |c| (c & 0xFF) >> 6),
            );
            let table = if shut {
                &self.level.door_shut_sounds
            } else {
                &self.level.door_moving_sounds
            };
            if let Some(&sound) = table.get(kind) {
                self.play_sound(sound, at, tick);
            }
        }
        self.wake(&found.wakes, view, tick);
        // A missile's a record outside the actors: nothing picked (`clicks::pick` tests the range).
        // A layer's, a copy at DS:627C: none either.
        let sources: Vec<(bool, usize)> = self
            .shown
            .iter()
            .map(|s| {
                (
                    s.effect || s.missile || s.layer.is_some(),
                    if s.missile || s.layer.is_some() { 0xFFFF } else { s.index },
                )
            })
            .collect();
        for &pick in floor_picks.iter().chain(&found.picks) {
            clicks::pick(&mut self.view, &mut self.picked, pick, &sources);
        }
        for &(k, frame, flags, look) in &found.records {
            let Some(&(effect, index)) = sources.get(k) else {
                continue;
            };
            // A layer's writes go to its copy, which the next pass makes again.
            if self.shown.get(k).is_some_and(|s| s.layer.is_some()) {
                continue;
            }
            if let Some(s) = self.shown.get(k).filter(|s| s.missile) {
                if let Some(m) = self.missiles.records.get_mut(s.index) {
                    (m.frame, m.flags, m.look) = (frame, flags, look);
                }
                continue;
            }
            let records = if effect {
                &mut self.hit_effects
            } else {
                &mut self.actors
            };
            if let Some(r) = records.get_mut(index) {
                (r.frame, r.flags, r.look) = (frame, flags, look);
            }
        }
        // +0C2AE, +0C2B5: the records the renderer moved after drawing them.
        for &(k, dx, dy) in &found.moved {
            let Some(s) = self.shown.get(k).filter(|s| s.layer.is_none()) else { continue };
            let (x, y) = if s.missile {
                match self.missiles.records.get_mut(s.index) {
                    Some(m) => (&mut m.x, &mut m.y),
                    None => continue,
                }
            } else {
                let records = if s.effect { &mut self.hit_effects } else { &mut self.actors };
                match records.get_mut(s.index) {
                    Some(r) => (&mut r.x, &mut r.y),
                    None => continue,
                }
            };
            *x = x.wrapping_add(dx as u16);
            *y = y.wrapping_add(dy as u16);
        }
        self.view.faced = found.faced;
        self.view.door = found.door.to_vec();
        self.view.flat_look = found.flat_look;
        self.cell_text(view, tick);
    }

    /// One walk of the view's (the floor's, or the walls' with `walls`), unpainted: what it found, and the
    /// doors it stepped.
    fn walk(
        &mut self,
        camera: view::Camera,
        walls: bool,
    ) -> (view::Found, Vec<(u16, u8)>, Vec<(bool, u16)>) {
        let level = &self.level;
        let (map, floor) = (
            self.map.as_deref().unwrap_or(&[]),
            self.floor.as_deref().unwrap_or(&[]),
        );
        let flats = textures::level_flats(level.inf_key());
        let mut listed: Vec<view::Listed> = self
            .shown
            .iter()
            .map(|s| {
                let picture = match listed_picture(
                    s,
                    level,
                    &level.people_pictures,
                    (self.town.climate_row, self.town.weather),
                ) {
                    Some(name) => Some(textures::picture(&name)),
                    None if s.record.state & 0xC0 != 0xC0
                        && u16::from(s.record.state) >= level.flat_base =>
                    {
                        flats
                            .get(usize::from(u16::from(s.record.state) - level.flat_base))
                            .and_then(|f| f.bytes.as_deref())
                    }
                    None => None,
                };
                listed(s, picture)
            })
            .collect();
        link_same(&self.shown, &mut listed);
        // The game's block, made only if the renderer's moves ask for a word of it.
        let memory = || self.game_block();
        let (mut buffer, mut near_depth) = (Vec::new(), 0);
        let painter = view::Painter {
            buffer: &mut buffer,
            pages: &[],
            clip: view_clip(level),
            projection: projection(level),
            dark: 0,
            dither: DITHER,
            unlit: true,
            near_depth: &mut near_depth,
            paint: false,
            last_steps: self.view.face_steps,
            first_page: first_page(),
            mapped: None,
        };
        let cells = view_cells(map, self.map2.as_deref().unwrap_or(&[]), floor, level, &self.sight, &self.flags);
        let mut walk = view::Walk::new(
            cells,
            eye(
                level,
                &self.sight,
                &self.flags,
                &self.missiles.lights,
                camera,
            ),
            painter,
        );
        walk.sprites = Some(view::Sprites {
            records: &level.flats,
            base: level.flat_base,
            pictures: flats,
            lights: &[],
            listed: &listed,
            frames: self.clock.frames as u8,
            counts: &level.flat_frames.0,
            given: &[],
            memory: Some(&memory),
            province: self.location.province,
        });
        let door = |i: usize| self.view.door.get(i).copied().unwrap_or(0);
        let click = |i: usize| self.view.click.get(i).copied().unwrap_or(0);
        walk.found = Some(view::Found {
            mouse_x: self.mouse.x,
            click: (click(0), click(1)),
            faced: 0xFFFF,
            door: [0, 0, door(2), door(3)],
            flat_look: self.view.flat_look,
            ..view::Found::default()
        });
        walk.begin(self.view.side());
        walk.fading = self.view.moving_walls.clone();
        walk.steps = true;
        if walls {
            walk.walls();
        } else {
            walk.floor();
        }
        let fading = std::mem::take(&mut walk.fading);
        let (found, doors, side) = (
            walk.found.take().unwrap_or_default(),
            std::mem::take(&mut walk.doors),
            walk.side_left(),
        );
        let sounds = std::mem::take(&mut walk.door_sounds);
        let face_steps = walk.painter.last_steps;
        drop(walk);
        self.view.face_steps = face_steps;
        self.view.moving_walls = fading;
        self.view.set_side(side);
        (found, doors, sounds)
    }

    /// `+0DFDB`: the liquid's animation `file` read into the pages (as it is) unless DS:CD00 names it, or without the
    /// animation's pages (DS:C8F2 negative).
    pub(crate) fn liquid_read(&mut self, file: u16) {
        if (rrc_runtime::original::program().bytes(WATER_PAGE, 1)[0] as i8) < 0 {
            return;
        }
        if self.liquid_pages.read != file {
            self.liquid_pages = LiquidPages { read: file, step: None };
        }
    }

    /// `+002F2`, at a light step outdoors: DS:CD00 FFFFh, the water's animation read anew (`+0DFDB`), and its bytes
    /// recoloured through DS:CCC2's tables at the step (`+22C6E` over its three contexts).
    pub(crate) fn liquid_lit(&mut self, step: u16) {
        self.liquid_forgotten();
        self.liquid_read(WATER_FILE);
        if self.liquid_pages.read == WATER_FILE {
            self.liquid_pages.step = Some(step);
        }
    }

    /// The byte the liquid's pages hold at context 6's 4D76h, in the 5th of the animation's frames (`+0DFDB`'s last file, as
    /// `+002F2` recoloured it); none with no file named, a screen's picture over it.
    pub(crate) fn liquid_byte(&self) -> Option<u8> {
        let water = match self.liquid_pages.read {
            WATER_FILE => true,
            LAVA_FILE => false,
            _ => return None,
        };
        let byte = textures::liquid_byte(water);
        let Some(step) = self.liquid_pages.step else { return Some(byte) };
        let dark = self.sight.dark.first().copied().unwrap_or(0);
        let lights = textures::sprite_lights(dark, self.town.fog & 0x80 != 0);
        Some(lights.get(usize::from(step) + usize::from(byte)).copied().unwrap_or(byte))
    }

    /// DS:CD00 FFFFh: no file named, so the next `+0DFDB` reads.
    pub(crate) fn liquid_forgotten(&mut self) {
        self.liquid_pages.read = 0xFFFF;
    }

    /// `+0D476`, each pass: a dissolving wall that's got to 0Dh is gone, one coming back at 0 is whole.
    /// `+0E12E`, as the camera's 512-unit block changes (it's `moved_position`, which the view draws from): the view's
    /// lights are the camera's and each of the level's whose distance (max + min / 4) from it is under
    /// `light_reach`, its radius less a quarter and an eighth. Not with `world_flags` & 8000h.
    pub(crate) fn near_lights_step(&mut self) {
        if self.flags.world & 0x8000 != 0 {
            return;
        }
        let (x, y) = (self.moved.x, self.moved.y);
        let block = (x >> 9).wrapping_add(y >> 9);
        if self.sight.light_block == block {
            return;
        }
        self.sight.light_block = block;
        self.sight.near_light_count = 1;
        let count = usize::from(self.level.light_count);
        if count * 3 > self.level.lights.len() {
            unported(
                "more lights than `level_lights` holds: the original reads on (ACD.EXE+0E160)",
            );
        }
        let mut place = 0;
        for light in self.level.lights.chunks_exact(3).take(count) {
            let (dx, dy) = (
                (light[0].wrapping_sub(x) as i16).wrapping_abs() as u16,
                (light[1].wrapping_sub(y) as i16).wrapping_abs() as u16,
            );
            if (dx.min(dy) >> 2).wrapping_add(dx.max(dy)) >= self.sight.light_reach {
                continue;
            }
            if self.sight.near_lights.len() < place + 3 {
                unported(
                    "more near lights than `near_lights` holds: the original writes on (ACD.EXE+0E18B)",
                );
                break;
            }
            let quarter = light[2] >> 2;
            self.sight.near_lights[place] = light[0];
            self.sight.near_lights[place + 1] = light[1];
            self.sight.near_lights[place + 2] =
                light[2].wrapping_sub(quarter).wrapping_sub(quarter >> 1);
            place += 3;
            self.sight.near_light_count = self.sight.near_light_count.wrapping_add(1);
        }
    }

    /// `+0081A`, as a dungeon is entered: the level's lights from its map: each cell with a flat (the floor's low byte
    /// less 1, else the map's low byte with its high byte 80h) whose record has a light (+4, its radius's high byte), at the
    /// cell's middle.
    pub(crate) fn lights_from_map(&mut self) {
        let (width, depth) = (
            usize::from(header_word(&self.level, 21)),
            usize::from(header_word(&self.level, 23)),
        );
        let flat_base = usize::from(self.level.flat_base);
        self.level.light_count = 0;
        let mut place = 0;
        for row in 0..depth {
            for column in 0..width {
                let at = row * 128 + column;
                let floor = self
                    .floor
                    .as_deref()
                    .and_then(|f| f.get(at))
                    .copied()
                    .unwrap_or(0);
                let map = self
                    .map
                    .as_deref()
                    .and_then(|m| m.get(at))
                    .copied()
                    .unwrap_or(0);
                let flat = if floor & 0xFF != 0 {
                    usize::from(floor & 0xFF) - 1
                } else if map >> 8 == 0x80 {
                    usize::from(map & 0xFF)
                } else {
                    continue;
                };
                let radius = self.level.flats.get((flat + flat_base) * 5 + 4).copied();
                let Some(radius) = radius else {
                    unported(
                        "a flat's light past `flat_records`: the original reads on (ACD.EXE+00861)",
                    );
                    continue;
                };
                if radius == 0 {
                    continue;
                }
                if self.level.lights.len() < place + 3 {
                    unported(
                        "more lights than `level_lights` holds: the original writes on (ACD.EXE+0086C)",
                    );
                    continue;
                }
                self.level.lights[place] = 0x40 + column as u16 * 0x80;
                self.level.lights[place + 1] = 0x40 + row as u16 * 0x80;
                self.level.lights[place + 2] = u16::from(radius) << 8;
                place += 3;
                self.level.light_count = self.level.light_count.wrapping_add(1);
            }
        }
        self.sight.light_block = 0xFFFF;
    }

    fn moving_walls_step(&mut self) {
        let Some(map) = self.map.as_deref_mut() else {
            return;
        };
        let walls = &mut self.view.moving_walls;
        for i in 0..walls.len().min(64) / 2 {
            if walls[i] == 0xFFFF {
                continue;
            }
            let at = usize::from(walls[i] >> 1);
            let [mode, progress] = walls[i + 32].to_le_bytes();
            if mode == 0 {
                if progress == 0x0D {
                    walls[i] = 0xFFFF;
                    map[at] = 0;
                }
            } else if progress == 0 {
                walls[i] = 0xFFFF;
                map[at] &= 0x3F3F;
            }
        }
    }

    /// The wake hook (ACD.EXE+25F11, at DS:CD56) for each creature's place a walk met.
    fn wake(&mut self, wakes: &[(u16, u16, u8, u16)], view: (u16, u16), tick: &Tick) {
        for &(x, y, number, cell) in wakes {
            let mut blend = None;
            let party = crate::people::party(&self.saved);
            wake::Waking {
                actors: &mut self.actors,
                actor_cells: &mut self.actor_cells,
                missile_hit: &mut self.missile_hit,
                scratch_level: &mut self.scratch_level,
                texts_first: &mut self.texts_first,
                creatures: self.creatures.as_deref_mut().unwrap_or(&mut []),
                player: &mut self.player,
                counts: &mut self.counts,
                level: &mut self.level,
                map: self.map.as_deref_mut().unwrap_or(&mut []),
                floor: self.floor.as_deref().unwrap_or(&[]),
                random: &mut self.random,
                held_items: &mut self.held_items,
                woken_flat: &mut self.woken_flat,
                flats_woken: &mut self.flats_woken,
                drawn_flat_byte: &mut self.drawn_flat_byte,
                view,
                carried: &mut self.saved.enemies,
                party,
                levels_read: &self.spells.levels_read,
                blend: &mut blend,
                inputs: tick.inputs,
                spell_records: (&self.spells.general, &self.spells.own),
                status: &mut self.spells.status,
                effect: &mut self.effect,
                creature_segment: self.spells.creature_segment,
                interface_stale: &mut self.interface.stale,
            minutes: self.clock.minutes,
            rest_room: &mut self.resting.room,
            taunted: &mut self.encounter_taunted,
            loaded_80: self.games.loaded_80,
            spell_timers: &mut self.spells.timers,
            }
            .flat_drawn(x, y, number, cell);
            if let Some((a, b)) = blend {
                self.drawn.push(drawn::Drawn::BlendColours(a, b));
            }
        }
    }

    /// `+0D39B`, after the walls' walk: the camera cell's first entry in `level_texts`; its text, unless FFh
    /// or the one last given (`cell_text_shown`), through the hook DS:CD52 (ACD.EXE+00628); its sound
    /// likewise (`cell_sound_played`, through DS:CD46: play_sound at the entry's cell, +0D3DE). A cell without
    /// one makes both FFh.
    fn cell_text(&mut self, view: (u16, u16), tick: &Tick) {
        let count = usize::from(self.level.text_count);
        if count == 0 {
            return;
        }
        let key = (view.1 >> 7 << 8) | (view.0 >> 7 & 0xFF);
        let Some(i) = (0..count).find(|&i| self.level.texts.get(2 * i) == Some(&key)) else {
            (self.view.text_shown, self.view.sound_played) = (0xFF, 0xFF);
            return;
        };
        let [text, sound] = self
            .level
            .texts
            .get(2 * i + 1)
            .copied()
            .unwrap_or(0)
            .to_le_bytes();
        if text != 0xFF && text != self.view.text_shown {
            self.view.text_shown = text;
            // +0A8EF: DS:CD52's task runs while its segment is set; the places set +00628 alone.
            match self.town.cell_text_task {
                task if task >> 16 == 0 => {}
                // `player_cell` as +0C960 made it for the walls' walk: x's cell doubled in its low byte alone (map_cell's
                // offset replaces it after), so from a cell x of 128 on it isn't the camera's cell (quirk
                // `cell_text_kind_from_cell`).
                places::CELL_TEXT_TASK => {
                    let player_cell = (view.1 >> 7 << 8) | (view.0 >> 7 << 1 & 0xFF);
                    clicks::cell_text(&mut self.level, &mut self.message, player_cell)
                }
                _ => unported("a cell's text task other than +00628 (DS:CD52, ACD.EXE+0D3C6)"),
            }
        }
        if sound != 0xFF && sound != self.view.sound_played {
            self.view.sound_played = sound;
            // The entry's cell, its low byte doubled: as `player_cell` has one. Read back from the entry after its
            // text's task, which marked a once-text's taken (quirk `cell_sound_at_taken_key`: cell FFFEh).
            let key = match self.level.texts.get(2 * i) {
                Some(&now) if rrc_runtime::keeps("cell_sound_at_taken_key") => now,
                _ => key,
            };
            let [x, y] = key.to_le_bytes();
            self.play_sound(sound, u16::from_le_bytes([x.wrapping_add(x), y]), tick);
        }
    }

    /// ACD.EXE+23A65, in the command keys: the walk's and the turn's speeds from the player's attribute 4
    /// and load, and the enemies' from theirs, for as many enemy slots from the first as there are active
    /// enemies (`counts.enemies`), whichever slots they are in (quirk `speeds_by_count`).
    fn speeds(&mut self) {
        let share = u32::from(self.player.record.attributes[4]) * 20 >> 8;
        let left = 0x100 - u32::from(self.player.record.encumbrance);
        // MUL, then SHRD AX, DX, 8: the 32-bit product's bits 8 to 23.
        self.movement.max_speed = (((share * left) >> 8) as u16).wrapping_add(20);
        self.movement.base_speed = self.movement.max_speed;
        self.movement.turn_speed = (share >> 1) as u16 + 13;
        let gone = (u16::from(self.level.gone_state).wrapping_add(self.level.flat_base)) as u8;
        let creatures = self.creatures.as_deref().unwrap_or(&[]);
        for a in self
            .actors
            .iter_mut()
            .skip(15)
            .take(if rrc_runtime::keeps("speeds_by_count") {
                usize::from(self.counts.enemies)
            } else {
                8
            })
        {
            if a.flags & 0x4000 != 0 || a.state == 0xC5 || a.state == gone {
                continue;
            }
            let Some(c) = creatures.get(usize::from(a.data / 1054)) else {
                continue;
            };
            a.speed = (u16::from(c.attributes[4]) * 20 >> 8) + 20;
        }
    }
}

/// The interface's layout (DS:883E, `+04F1B` copies it): the view's rectangle (x0, y0, x1, y1) and the height
/// the mouse is put at.
const INTERFACE_LAYOUT: u32 = 0x4423E;

/// A message box's flags (+1733B): centred on the clip, kept under it, and 4000h.
const MESSAGE_BOX: u16 = 0x4007;

/// A sync point's gate's sources (`knowledge/ticks.toml`'s `when_changed`): none for one not gated.
fn gate_sources(sync: &str) -> &'static [String] {
    static SYNCS: std::sync::OnceLock<std::collections::BTreeMap<String, Vec<String>>> =
        std::sync::OnceLock::new();
    #[derive(Deserialize)]
    struct Ticks {
        sync: Vec<Sync>,
    }
    #[derive(Deserialize)]
    struct Sync {
        name: String,
        #[serde(default)]
        when_changed: Vec<String>,
    }
    SYNCS
        .get_or_init(|| {
            let ticks: Ticks = toml::from_str(include_str!("../../knowledge/ticks.toml"))
                .unwrap_or_else(|e| panic!("knowledge/ticks.toml: {e}"));
            ticks
                .sync
                .into_iter()
                .map(|s| (s.name, s.when_changed))
                .collect()
        })
        .get(sync)
        .map_or(&[], Vec::as_slice)
}

impl Simulation for Arena {
    /// The port starts from a transplant of the original (the dungeon's state at a tick).
    /// From power-on, the state starts from the program's own initial data (Rrecreate D135): the speeds, the
    /// mouse's bounds, the actors' and hit effects' free flags, the time of day... as the loader leaves them.
    const INITIAL_DATA: bool = true;

    /// The state a transplant's mapped fields go over (its unmapped fields: the port's own, a transplant into the
    /// world is in the game), and from power-on the program's initial data (`power_on` makes it the main menu's).
    fn start() -> Arena {
        let mut arena = Arena::default();
        // The start-up's screens leave the clip the screen's (+09A98).
        arena.clip = screen_clip();
        // DS:C37F (the MIF's name) and DS:C2B5 (the INF's): 13 bytes, none at power-on.
        arena.level.mif = vec![0; 13];
        arena.level.inf = vec![0; 13];
        arena.level.targets = vec![0; 64];
        arena
    }

    /// A transplant, the town's lists made again where they can be (`town_lists_again`).
    fn transplant(mapped: rrc_runtime::serde_json::Value) -> Result<Self, String> {
        let mut arena: Arena = rrc_runtime::serde_json::from_value(mapped)
            .map_err(|e| format!("the transplant doesn't fit the port's state: {e}"))?;
        arena.town_lists_again();
        arena.horizon_given();
        Ok(arena)
    }

    /// The start-up's pass (Rrecreate D134), what its code does to the image's data: `random_reseed` (+06FC2) from
    /// `+21EE0` (AX 0) seeds the generator from the BIOS clock (`bios_clock`, read at +09D6A and +09D6D), its low bit
    /// set, its pool none; `+15391` the game's number from the command line (`command_line`, `startup.rs`), and
    /// with arguments `+11FAA` their sound options; the intro (+01246) reads the mouse (update_mouse); the main
    /// menu's screen of buttons (`main_menu.rs`) to its first poll.
    fn power_on(&mut self, tick: &Tick) {
        self.music_driver.begin(tick.inputs);
        self.menu_return = FROM_MENU;
        let low = tick.inputs.at_site("ACD.EXE+09D6A").u16("bios_clock");
        let high = tick.inputs.at_site("ACD.EXE+09D6D").u16_at("bios_clock", 1);
        self.random.seed = (u32::from(high) << 16 | u32::from(low)) | 1;
        (self.random.pool_left, self.random.pool_size) = (0, 0);
        // +21F34: the ceiling's texture the page frame's first.
        self.level.ceiling_texture = inf::PAGE_FRAME;
        // +21FBE: the tiles read (+21F83 to +21FB6), DS:103A's made current.
        self.drawn.push(drawn::Drawn::Tiles(interface::MARBLE2));
        let tail = tick
            .inputs
            .at_site("ACD.EXE+00126")
            .bytes("command_line")
            .to_vec();
        self.game_number(&tail);
        // +05DD3: the expanded memory allocated (EMS handle 1), its pages zeros: the automap's seen record among them.
        self.automap_seen = vec![0; automap::SEEN];
        // +261FA, +261E9: the running game's files deleted, the new game's (*.65) copied to them.
        self.new_game_files();
        // +15428 with location 23h, from the current location's record as the image has it.
        self.set_location(0x23);
        // +0102E: with arguments past the program's name (argc 2 or more), +11FAA.
        let arguments = startup::arguments(&tail);
        if !arguments.is_empty() {
            self.digital_checked = self.command_line(&arguments);
            self.digital_loaded = self.digital_checked;
        }
        // The song playing and the hold as the image has them (not mapped yet: the driver's state isn't either).
        let image = |at: u16, len| rrc_runtime::original::program().bytes(music::DS + u32::from(at), len).to_vec();
        self.music.playing = u16::from_le_bytes([image(SONG_PLAYING, 2)[0], image(SONG_PLAYING, 2)[1]]);
        self.music.hold = image(SONG_HOLD, 1)[0];
        self.music.cinematic_kept = image(CINEMATIC_SONG_KEPT, 1)[0];
        // +01246, the intro: the music let go (+2FE28; none yet), its song (+2FA0F with DS:4D7A), then its show
        // (`story.rs`). Played live (no recorded run), the show goes on at the ticks of its own wait, the main menu
        // after it.
        self.music_driver.stop_song(tick);
        self.music_driver.start_song(&music::name_at(INTRO_SONG), self.settings.music_volume);
        if !story::recorded(tick) {
            self.live_story = Some(story::Live::new(story::Show::Intro));
            self.music_driver.finish();
            return;
        }
        let shown = self.show(story::Show::Intro, tick);
        self.story = Some(shown);
        self.main_menu_first(tick);
        self.music_driver.finish();
    }

    /// world_loop (ACD.EXE+0A26F): one pass, from the sync point (ACD.EXE+0A446) to the next; or from a
    /// screen's wait for a click (`click`), one poll of it.
    fn step(&mut self, tick: &Tick) {
        self.music_driver.opl.clear();
        self.music_driver.synth.notes.clear();
        // The music driver follows the pass's services and calls in their order (D174), its last services at the end.
        self.music_driver.begin(tick.inputs);
        if let Some(next) = self.music_driver.faded() {
            self.song_begins(next);
        }
        self.map_blocks = tick
            .inputs
            .runs()
            .iter()
            .filter(|(name, _)| name == "map_allocated" || name == "map_read_back")
            .map(|(_, call)| call.get("dx") as u16)
            .collect();
        self.page_blocks = tick
            .inputs
            .runs()
            .iter()
            .filter(|(name, _)| name == "spell_page_block")
            .map(|(_, call)| call.get("dx") as u16)
            .collect();
        self.pass(tick);
        self.music_driver.finish();
    }
}

impl Arena {
    /// The level's map allocated (`+0533C` for 8000h bytes): by load_level (`+0E8A1`) or read back by `+0A72E`
    /// (`+0A734`: after `+0A611` let it go, and a saved game's read). Its segment is DOS's answer, which the port
    /// doesn't model: the pass's next (`map_blocks`); played on its own, as the sessions show it: load_level's in a
    /// town's streets and a made dungeon at 6D5Eh, elsewhere 73DFh (the planes' tables allocated before it took the
    /// heap's first 681h paragraphs), and read back at 6D5Eh (allocated first).
    pub(crate) fn map_block(&mut self, read_back: bool) {
        self.level.map_segment = self.map_blocks.pop_front().unwrap_or_else(|| {
            let made = self.level.mif_name().first() == Some(&b'#');
            if read_back || self.level.location_kind == 0 || made { 0x6D5E } else { 0x73DF }
        });
    }

    /// `+0C8FE` (by `+0A611` as the level is written away, and world_loop's end): the level's map's block let go,
    /// `level_map_segment` 0.
    pub(crate) fn map_let_go(&mut self) {
        self.level.map_segment = 0;
    }

    /// A song's name at `offset` in DS, as the game has it there: the dungeon's with its track.
    pub(crate) fn song_name(&self, offset: u16) -> Vec<u8> {
        let mut name = music::name_at(offset);
        if offset == DUNGEON_SONG {
            if let Some(digit) = name.get_mut(7) {
                *digit = self.music.track;
            }
        }
        name
    }

    /// `+239F6`: the song whose name is at `offset` in DS, unless the driver isn't loaded, it is the one playing or a
    /// song holds the others off; the song at DS:4272 holds them for 30. The song playing let go (+2FE28), this one
    /// started (+2FA0F). Quirk `song_change_holds_world`: the second +2FE28 waits as the song fades is a second the world
    /// stands still; fixed, the world goes on and the song begins once the other is silent.
    fn play_song(&mut self, offset: u16, tick: &Tick) {
        if !self.music_driver.loaded() || self.music.playing == offset || self.music.hold != 0 {
            return;
        }
        if offset == HOLDING_SONG {
            self.music.hold = 0x1E;
        }
        self.music.playing = offset;
        if !rrc_runtime::keeps("song_change_holds_world") {
            self.music_driver.fade_to(offset);
            return;
        }
        self.music_driver.stop_song(tick);
        self.song_begins(offset);
    }

    /// The song let go (+2FE28), then the picture faded to black (+16EF6), as a building is entered or a film begins: the
    /// view stands for the second the song has (quirk `song_change_holds_world`). Fixed, the picture goes first, and the
    /// second is the black's.
    pub(crate) fn song_and_picture_out(&mut self, tick: &Tick) {
        let kept = rrc_runtime::keeps("song_change_holds_world");
        if !kept {
            self.drawn.push(drawn::Drawn::Darkened);
        }
        self.music_driver.stop_song(tick);
        if kept {
            self.drawn.push(drawn::Drawn::Darkened);
        }
    }

    /// The song whose name is at `offset` in DS started (+2FA0F).
    fn song_begins(&mut self, offset: u16) {
        let name = self.song_name(offset);
        self.music_driver.start_song(&name, self.settings.music_volume);
    }

    /// Before the pass reads the devices: played live, they are read again if what it drew since it last did takes time to
    /// show (a screen closed by Esc, its fade and what is read behind it: the key is let go by then; Rrecreate D274).
    fn devices_again(&mut self, tick: &Tick) {
        let from = self.drawn_read.min(self.drawn.len());
        if self.drawn[from..].iter().any(drawn::Drawn::takes_time) {
            tick.inputs.worked();
        }
        self.drawn_read = self.drawn.len();
    }

    /// The tick's pass, from its sync point to the next one.
    fn pass(&mut self, tick: &Tick) {
        self.spells.levels_read = crate::status_effects::LevelsRead::of(tick.inputs);
        // A gated sync point's tick: its sources now are its gate's (D129).
        let sources = gate_sources(tick.sync);
        if !sources.is_empty() {
            let sources: Vec<&str> = sources.iter().map(String::as_str).collect();
            self.gates.ticked(tick.sync, &sources, tick.inputs);
        }
        self.drawn.clear();
        self.drawn_read = 0;
        self.view_drawn = None;
        self.gauges_drawn = false;
        self.people_carried();
        if self.level.creature_kind.is_none() {
            self.level.creature_kind = self.monster_kind();
        }
        self.flakes.clear();
        self.raindrops.clear();
        self.waited = 0;
        self.pointer_rounds = 0;
        // Each tick's sounds are its pass's: a screen's poll after the pass that opened it makes none of that pass's.
        self.sounds.clear();
        self.sounds_pass_from = 0;
        self.narrated.clear();
        self.level.tables.drawn_builds.clear();
        self.level.tables.drawn_allocated = None;
        self.cinematic = None;
        self.story = None;
        self.pass_shows.clear();
        self.cinematic_first = None;
        if tick.sync == "cinematic" {
            self.cinematic_tick(tick);
            return;
        }
        if tick.sync == "show" {
            self.show_tick(tick);
            return;
        }
        if tick.sync == "message" {
            self.message_answered(tick);
            return;
        }
        match self.stage {
            Stage::MainMenu => return self.main_menu(tick),
            Stage::Creation => return self.creation_tick(tick, true),
            Stage::Game => {}
        }
        if tick.sync != "play" {
            self.click(tick);
            return;
        }
        self.world_pass(tick);
    }

    /// world_loop's pass from its sync point (+0A446: the frame counted, the pass's tables cleared) to the next, or
    /// to a screen the hotkeys open.
    fn world_pass(&mut self, tick: &Tick) {
        self.clock.frames = self.clock.frames.wrapping_add(1);
        // +0A453: past clear_pass_tables, the loop ends here when `world_flags` has 80h (set late in the pass before,
        // as a journey's arrival text closes): the place left with the renderer's lists empty, nothing updated.
        if self.flags.world & 0x80 != 0 {
            self.shown.clear();
            self.level_left(tick);
            return;
        }
        self.from_top(tick);
    }

    /// world_loop's pass from its top (+0A2B7) to its wait for the timer, or to a screen the hotkeys open: a pass
    /// from the sync point's after it, a level's first from world_loop's entry.
    fn from_top(&mut self, tick: &Tick) {
        self.devices_again(tick);
        // The loop's top keeps the timer count (ACD.EXE+0A2B7, read after the sync point: the clock may
        // have ticked); the wait at the pass's end waits for the count to pass it.
        self.clock.pass_start = tick.inputs.at_site("ACD.EXE+0A2B7").u16("timer_count");
        // +0A2CE: view_clip (+0A5D1): the clip kept (DS:BA58), the view's made the clip.
        self.view_clip();
        // What the command keys draw over the view is the pass's own (the weapon, `+03B8E`, the keys carried, `+04D2F`,
        // the cell's message, `+00550`, the status line's text, `+00511`): one that stops before them (a quest
        // dungeon's way out in move_player, `+04563`) draws none.
        (self.weapon.drawn, self.weapon.hand_drawn) = (None, None);
        self.keys_drawn.clear();
        (self.message_shown, self.status_shown) = (false, None);
        (self.exit_closed, self.exit_from_bar) = (false, false);
        // A pass's sounds from here: those started before it in the tick (a house's lock opened before its level is
        // entered) are still sounded.
        self.sounds_pass_from = self.sounds.len();
        self.rest_shown = None;
        self.fog_drawn = None;
        self.status_boxed = None;
        self.status_held = false;
        self.level_drawn = None;
        self.view_cells = None;
        self.steps_from = None;
        // The flakes drawn are this pass's (`+0A8FB`), over its own view: a level entered in the tick leaves the last
        // view's behind.
        self.flakes.clear();
        self.raindrops.clear();
        // The view is drawn from where the last pass left it, with what an edit wrote at the sync point since.
        self.view_camera = Some(view::Camera {
            x: self.moved.x as i16,
            z: self.moved.z,
            y: self.moved.y as i16,
            angle: self.player.angle,
        });
        // update_actors (ACD.EXE+01854, through the first ACD.EXE+0A8EF), from the view's position the
        // last pass left.
        let view = (self.moved.x, self.moved.y);
        let mut listed = Vec::new();
        let mut played = Vec::new();
        self.steps_from = Some(self.drawn.len());
        self.creatures_seen(view, &mut listed, &mut played).update_actors();
        if let Some(at) = self.broken_item.take() {
            self.item_breaks(tick, at, false);
        }
        self.self_casts_applied(&mut played);
        // The sounds the actors played (play_sound), in their order, and the missiles' (+2A131, after them).
        self.step_sounds(std::mem::take(&mut played), tick);
        let played = self.missiles_step(&mut listed, tick);
        self.step_sounds(played, tick);
        self.boxed_before_view();
        // The renderer's lists (`clear_pass_tables` empties them first), as the view will draw them.
        // A place left in the last pass: its lists still there, by the records as they are now.
        let mut stale = std::mem::take(&mut self.stale_shown);
        for s in stale.iter_mut().filter(|s| !s.missile) {
            let records = if s.effect { &self.hit_effects } else { &self.actors };
            if let Some(r) = records.get(s.index) {
                s.record = r.clone();
            }
        }
        // DS:651C: the layers' flat numbers, from the flats' pictures' count (DS:D432: `flat_base` and the level's).
        let mut layer_flat =
            self.level.flat_base.wrapping_add(textures::level_flats(self.level.inf_key()).len() as u16);
        let mut layers = 0u8;
        let fresh: Vec<Shown> = listed
            .iter()
            .map(|l| {
                if l.missile {
                    // The cell it was listed at (`+0BFC0`: its column's list, its row): a missile listed as it is
                    // thrown is drawn there, the record read as it is when drawn.
                    let mut shown = self.missile_shown(l.index);
                    shown.cell = l.cell;
                    return shown;
                }
                if l.layer != 0 {
                    let shown = self.layer_shown(l, layer_flat, layers);
                    (layer_flat, layers) = (layer_flat.wrapping_add(1), layers.wrapping_add(1));
                    return shown;
                }
                let record = if l.effect {
                    &self.hit_effects[l.index]
                } else {
                    &self.actors[l.index]
                };
                let creature = usize::from(record.data / creatures::RECORD);
                let race = match self.creatures.as_deref() {
                    Some(c) if !l.effect && l.index >= creatures::ENEMIES => {
                        c.get(creature).map_or(0, |c| c.race)
                    }
                    _ => 0,
                };
                Shown {
                    cell: l.cell,
                    record: record.clone(),
                    race,
                    effect: l.effect,
                    missile: false,
                    index: l.index,
                    layer: None,
                }
            })
            .collect();
        stale.extend(fresh);
        self.shown = stale;
        self.shown_people = Some(self.level.people_pictures.clone());
        // The 3D view is the presentation's, but for the player's cell the view finds (ACD.EXE+0C923), from the
        // view's position as the last pass left it.
        let (x, y) = (self.moved.x, self.moved.y);
        self.player.cell = (y >> 7 << 8) | (x >> 7 << 1);
        // The walk's steps (ACD.EXE+0FCF6, world_loop +0A2D7), from `moved_position` as the last pass left it:
        // the view's position.
        if let Some(id) = self.steps.walk((x, y), self.flags.world, self.flags.world2) {
            self.play_sound(id, self.player.cell, tick);
        }
        // +0A2EC: the camera's light where `moved_position` is.
        self.sight.camera = [x, y];
        // +0A483: the water's animation outdoors or with `liquid_seen` 1, else the lava's (`+0DFDB`).
        let water = self.flags.world & 4 != 0 || self.sight.liquid == 1;
        self.liquid_read(if water { WATER_FILE } else { LAVA_FILE });
        // The view's walks: the liquid they pass over (+0CAB6), which the logic reads too.
        let cells = view::Cells {
            map: self.map.as_deref().unwrap_or(&[]),
            map2: self.map2.as_deref().unwrap_or(&[]),
            floor: self.floor.as_deref().unwrap_or(&[]),
            width: header_word(&self.level, 21),
            height: header_word(&self.level, 23),
            wall_height: self.level.wall_height as i16,
            box_heights: &self.level.box_heights,
            box_caps: &self.level.box_caps,
            box_sides: &self.level.box_sides,
            floor_limit: self.level.floor_limit,
            chasm_walls: &self.level.chasm_walls,
            top_texture: self.level.top_texture,
            distance: self.sight.distance,
            flags: self.flags.world,
            flags2: self.flags.world2,
        };
        self.view_liquid = Some(self.sight.liquid);
        if let Some(kind) = view::liquid(
            &cells,
            (x, y, self.player.position.z),
            self.level.floor_limit,
        ) {
            self.sight.liquid = kind;
        }
        // The cells as the view starts: what the pass changes from here on (the view's own door steps too,
        // which the presentation takes again as it draws) is kept for the scene.
        let (drawn_map, drawn_floor) = (self.map.clone(), self.floor.clone());
        self.view_cells = Some(Box::new([self.map.clone(), self.floor.clone()]));
        // The view's walks, for what they do to the game.
        // +0A303, before the view. The moving lights as it draws with them: a spell thrown later in the pass adds one.
        self.near_lights_step();
        self.seen.moving_lights = self.missiles.lights.clone();
        // The view is drawn here (+0A325, +0A356), from the tables as the passes before left them. +0A8EF's stack check
        // (+047FD) put its caller's return address at DS:127A, its segment (0118h, never 0) at DS:127C: the tables are
        // due at input_frame's end, every pass a turn doesn't build them first.
        self.level.tables.drawn = self.level.tables.built;
        self.level.tables.drawn_rows = self.level.tables.built_rows;
        self.level.tables.drawn_builds = std::mem::take(&mut self.level.tables.builds);
        self.level.tables.drawn_allocated = self.level.tables.allocated.take();
        self.level.tables.due = true;
        self.view_walks((x, y), tick);
        self.view_walls = Some(self.view.moving_walls.clone());
        // move_player (ACD.EXE+0F57C), on a copy of the position that world_loop copies back.
        self.flags.world &= !0x2000;
        // input_frame draws the player's gauges first (ACD.EXE+290B8): health, fatigue (of the strength and
        // the endurance, Ãƒâ€” 64), magic.
        let r = &self.player.record;
        let most_fatigue = (u16::from(r.attributes[0]) + u16::from(r.attributes[5])) << 6;
        self.gauges_drawn = true;
        self.gauges = [
            r.hp,
            r.max_hp,
            r.stamina,
            most_fatigue,
            r.magic,
            r.max_magic,
        ];
        // Then the status line (+2826D): FFFEh's text cleared, and a click mode's (`view_click_modes`' third word)
        // shown until cleared (DS:7F35).
        if self.status.timer == 0xFFFE {
            self.status.timer = 0;
        }
        if self.view.click_modes.get(2).is_some_and(|&m| m != 0) {
            self.status = Status::shown(0x7F35, 0xFFFE);
        }
        let mut played = Vec::new();
        let mut exit = None;
        let mut paused = None;
        // move_player's top (+0F57C).
        self.fall_held = self.fall_held.saturating_sub(1);
        let mut walker = self.walker(&mut played, &mut exit, &mut paused);
        walker.mouse.bar = 0;
        walker.input_frame(tick);
        let stepped = walker.stepped;
        let leaves_after = walker.leaves_after;
        // +0F778's leaving task opened a screen in move_player (a dungeon's way out, the world map): the task now,
        // `moved_position` the step's tested place (the copy move_player works on), and the pass waits in the
        // screen; `input_frame`'s rest as it closes.
        if let Some(paused) = paused {
            self.moved = self.player.position.clone();
            if let Some((x, y)) = stepped {
                (self.moved.x, self.moved.y) = (x, y);
            }
            if let Some(exit) = exit.take() {
                self.exit_wall(exit, tick);
            }
            if self.world_map.is_some() {
                for (id, cell) in std::mem::take(&mut played) {
                    self.play_sound(id, cell, tick);
                }
                self.modal = Modal::WorldMap;
                let place = (self.location.province, self.location.id);
                self.rest = Some(Rest {
                    map: drawn_map,
                    floor: drawn_floor,
                    after_exit: true,
                    paused: Some(paused),
                    leaves: leaves_after.map(|(n, at)| (n, at, place)),
                    ..Rest::default()
                });
                return;
            }
            if self.walk_resumed(paused, false, tick, &mut played, (&drawn_map, &drawn_floor)) {
                return;
            }
        }
        // A bar button clicked (`click_bar`, +254DA, in input_frame's mouse zones, the last thing it does there): its
        // screen opens there, before the rest of move_player and the command keys, which go on as it closes (as after
        // the world map a way out opened: `after_exit`). `moved_position` is the copy move_player works on.
        if let Some(key) = self.mouse.bar_key.take() {
            if exit.is_some() {
                unported("a bar button clicked in the pass an exit wall was walked into (ACD.EXE+254DA)");
            }
            self.moved = self.player.position.clone();
            for (id, cell) in std::mem::take(&mut played) {
                self.play_sound(id, cell, tick);
            }
            let screen = self.hotkey_screen(key, tick);
            if let Some(status) = &mut self.status_boxed {
                status.from_bar = true;
            }
            if let Some(modal) = screen {
                self.modal = modal;
                self.rest = Some(Rest {
                    map: drawn_map,
                    floor: drawn_floor,
                    after_exit: true,
                    from_bar: true,
                    ..Rest::default()
                });
                return;
            }
        }
        self.after_input_frame(tick, exit, played, drawn_map, drawn_floor);
    }

    /// The walker on the game's state (`input_frame`'s).
    fn walker<'a>(
        &'a mut self,
        played: &'a mut Vec<(u8, u16)>,
        exit: &'a mut Option<places::Exit>,
        paused: &'a mut Option<movement::Paused>,
    ) -> Walker<'a> {
        let horizon = projection(&self.level).horizon as u16;
        let table_rows = self.level.table_rows(self.steps.bob);
        let clip = self.clip_now();
        Walker {
            boxes: Boxes { drawn: &mut self.drawn, waits: &mut self.message_waits, clip },
            movement: &mut self.movement,
            weapon: &mut self.weapon,
            mouse: &mut self.mouse,
            player: &mut self.player,
            flags: &mut self.flags,
            view: &mut self.view,
            map: self.map.as_deref_mut().unwrap_or(&mut []),
            level: &mut self.level,
            actor_cells: &self.actor_cells,
            played,
            spells: &mut self.spells,
            missiles: &mut self.missiles,
            random: &mut self.random,
            status: &mut self.status,
            pilfered: &mut self.pilfered,
            floor_cells: self.floor.as_deref_mut().unwrap_or(&mut []),
            sight_liquid: self.sight.liquid,
            horizon,
            joystick: self.keys.joystick,
            frames: self.clock.frames,
            missile_hit: &mut self.missile_hit,
            table_rows,
            floor: &mut self.floor_state,
            fall_held: &mut self.fall_held,
            pending_cast: &mut self.pending_cast,
            status_own: &mut self.status_own,
            formatted: &mut self.formatted,
            loot_kind: &mut self.loot_kind,
            scratch_level: &mut self.scratch_level,
            named: &mut self.named,
            leave_task: self.town.leave_task,
            exit,
            paused,
            stepped: None,
            leaves_after: None,
            water_flat: self.water_flat,
        }
    }

    /// `input_frame`'s rest after the screen its step's exit opened (`screen`), or after the level's change its stairs
    /// made. Its steps go on, and one into an exit wall again (the walk's momentum, `+0F8DD`'s loop) leaves again: its
    /// task, `moved_position` the step's place, and a screen it opens (the world map) waited in once more. True when
    /// the pass waits in a screen again.
    fn walk_resumed(
        &mut self,
        paused: movement::Paused,
        screen: bool,
        tick: &Tick,
        played: &mut Vec<(u8, u16)>,
        (drawn_map, drawn_floor): (&Option<Vec<u16>>, &Option<Vec<u16>>),
    ) -> bool {
        let (mut exit, mut again) = (None, None);
        let stepped = {
            let mut walker = self.walker(played, &mut exit, &mut again);
            // The zones' pointer is the one they put after the screen: its read back took off the one before.
            walker.mouse.bar = 0;
            walker.resume(paused, tick);
            walker.stepped
        };
        // Its zones' pointer on the bar, among what the pass draws: a journey's arrival draws on after it.
        if screen && self.mouse.bar == 1 {
            self.drawn.push(drawn::Drawn::BarPointer(self.mouse.bar_at.0, self.mouse.bar_at.1));
        }
        let Some(again) = again else {
            if exit.is_some() {
                unported("an exit wall walked into again as input_frame goes on after a screen, its step not paused");
            }
            return false;
        };
        self.moved = self.player.position.clone();
        if let Some((x, y)) = stepped {
            (self.moved.x, self.moved.y) = (x, y);
        }
        if let Some(exit) = exit.take() {
            self.exit_wall(exit, tick);
        }
        if self.world_map.is_some() {
            for (id, cell) in std::mem::take(played) {
                self.play_sound(id, cell, tick);
            }
            self.modal = Modal::WorldMap;
            self.rest = Some(Rest {
                map: drawn_map.clone(),
                floor: drawn_floor.clone(),
                after_exit: true,
                paused: Some(again),
                ..Rest::default()
            });
            return true;
        }
        self.walk_resumed(again, false, tick, played, (drawn_map, drawn_floor))
    }

    /// The world's pass after `input_frame`'s movement: an exit wall's work (`wall_hit`, in the movement), then its end
    /// (`+283EA`): the tables, the wilderness's window, a missile or a spell cast, the click modes; the floor under the
    /// player (`move_player`'s `+0F5A4`).
    fn after_input_frame(
        &mut self,
        tick: &Tick,
        exit: Option<places::Exit>,
        mut played: Vec<(u8, u16)>,
        drawn_map: Option<Vec<u16>>,
        drawn_floor: Option<Vec<u16>>,
    ) {
        // What the right button named (`+28E75`), before the click's work.
        if let Some(faced) = self.named.take() {
            self.faced_named(tick, faced);
        }
        // An exit wall walked into (`wall_hit`, in input_frame's movement): its work before input_frame's end.
        if let Some(exit) = exit {
            self.exit_wall(exit, tick);
            // +04563: a quest dungeon's way out opened the world map (in wall_hit): the pass waits in it and goes on
            // after it closes (`after_exit`: input_frame's end, then the rest).
            if self.world_map.is_some() {
                for (id, cell) in std::mem::take(&mut played) {
                    self.play_sound(id, cell, tick);
                }
                self.modal = Modal::WorldMap;
                self.rest = Some(Rest { map: drawn_map, floor: drawn_floor, after_exit: true, ..Rest::default() });
                return;
            }
        }
        // +283EA: DS:127C set, the tables built.
        if std::mem::take(&mut self.level.tables.due) {
            let rows = self.level.table_rows(self.steps.bob);
            self.level.tables.build(
                self.flags.world,
                self.player.position.z,
                self.player.angle,
                self.level.wall_height,
                rows,
            );
        }
        // +283FD: in the wilderness, the window moved with the view and its chunks read (+21A15): after the view, so
        // MAP2 as the view walked it is kept for the scene (`Seen`), as the map and the floor are.
        if self.flags.world2 & 0x200 != 0 && self.flags.world & 4 != 0 {
            let before = self.map2.clone();
            self.wild_chunks(true);
            if self.map2 != before && self.map2_drawn.is_none() {
                self.map2_drawn = Some(before);
            }
        }
        if let Some(i) = self.missiles.launched.take() {
            let shown = self.missile_shown(i);
            self.shown.push(shown);
        }
        if let Some(cast) = self.pending_cast.take() {
            self.spell_at_place(cast, tick);
        }
        // +28412, input_frame's end: what the place spells' counter shows.
        let mode = |at: usize| self.view.click_modes.get(at).copied().unwrap_or(0);
        self.place_clicks = [mode(0), mode(1)];
        if let Some(text) = interface::place_clicks(self.place_clicks) {
            self.texts_made(&text);
        }
        // +28415: a boat taken: `moved_position` (the player's place move_player works on, copied back) at its place,
        // at the water's height (FFECh), the place cleared.
        if self.boat_place[0] != 0 {
            self.player.position.x = self.boat_place[0];
            self.player.position.z = -0x14;
            self.player.position.y = self.boat_place[1];
            self.boat_place[0] = 0;
        }
        // +29D9F: a spell thrown works the weapon's type out again.
        if std::mem::take(&mut self.missiles.weapon_again) {
            self.weapon_type();
        }
        // +0F5A4: the floor under the player.
        self.floor_step();
        // +0F5A7: a special wall walked into and faced (DS:CB6A): the kept clip back (+0A606), the level's hook at
        // DS:C3AC called with it and the level's number pushed; every world's set-up makes the hook +04470, a far
        // return (+22A7B, its one writer), so the level stays and nothing follows it (+0F5CF). Then view_clip
        // (+0A5D1): the clip kept, the view's the clip, the horizon its middle row; DS:CB6A cleared (+0F5C8).
        if std::mem::take(&mut self.movement.special_wall) != 0 {
            self.clip = self.clip_kept.clone();
            self.view_clip();
            let rect = |i: usize| self.level.view_rect.get(i).copied().unwrap_or(0);
            self.steps.bob = rect(1).wrapping_add(rect(3)) >> 1;
        }
        self.after_exit(tick, played, drawn_map, drawn_floor);
    }

    /// The world's pass after an exit wall's work (and a world map it opened), from `+0A3C5`.
    fn after_exit(
        &mut self,
        tick: &Tick,
        mut played: Vec<(u8, u16)>,
        drawn_map: Option<Vec<u16>>,
        drawn_floor: Option<Vec<u16>>,
    ) {
        // +0A3A2: the snow's or the rain's fall.
        self.weather_step();
        // +0A3C5: world_loop's loop ends as `world_flags` has 80h, moved_position the player's (+0A3BE): before +0A606,
        // so the view's clip is left as the clip, which the next view_clip keeps.
        if self.flags.world & 0x80 != 0 {
            self.moved = self.player.position.clone();
            for (id, cell) in std::mem::take(&mut played) {
                self.play_sound(id, cell, tick);
            }
            self.level_left(tick);
            return;
        }
        // +0A3D7: +0A606, the kept clip back for the command keys.
        self.clip = self.clip_kept.clone();
        // +0A3AA..+0A3BE: move_player moved the player (on moved_position, copied back); +0A919: the view's
        // place 14 units behind.
        let (x, y) = view_position(&self.player);
        self.moved = Position {
            x,
            z: self.player.position.z,
            y,
        };
        self.moving_walls_step();
        // The sounds input_frame played (play_sound, ACD.EXE+23BCA), in its order.
        for (id, cell) in std::mem::take(&mut played) {
            self.play_sound(id, cell, tick);
        }
        // command_keys (ACD.EXE+0481E, through ACD.EXE+0A8EF).
        self.devices_again(tick);
        let mut commands = Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        };
        if let Some(text) = commands.first_keys(tick) {
            self.status = Status::shown(text, 10);
        }
        commands.slow_down();
        self.water_step(tick);
        // Then the rest's pass (+15F75).
        self.rest_pass(tick);
        // +048CF: `world_flags2` bit 0 the record's flags2 & 80h; the camera's light 320 (+048FB), or with the
        // record's flags2 & 100h (a light spell) the spell's (DS:1020's record, +22h) Ãƒâ€” 256 + 200h.
        self.flags.world2 &= !1;
        if self.player.record.flags2 & 0x80 != 0 {
            self.flags.world2 |= 1;
        }
        self.sight.light_radius = 0x140;
        // +048EC: a light spell's: its number (`spell_timers` +22h) x 256 + 200h.
        if self.player.record.flags2 & 0x100 != 0 {
            let at = self
                .spells
                .timers
                .get(0x22..0x24)
                .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
            self.sight.light_radius = (at << 8).wrapping_add(0x200);
        }
        // The music (ACD.EXE+22E35, in the command keys before the weapon): in a dungeon it clears
        // creature_near, and a new level draws a track.
        if self.flags.world & 4 != 0 {
            self.outdoor_music(tick);
        } else if self.level.location_kind == 4 {
            // +22EB0: the building's song (DS:0FF0's name).
            let song = self.town.building_song;
            self.play_song(song, tick);
        } else {
            self.creature_near = 0;
            if self.level.number != self.music.level {
                self.music.level = self.level.number;
                if self.music.fixed == 0 {
                    self.music.track = (self.random.word() as u8 % 5) + b'1';
                }
                self.play_song(DUNGEON_SONG, tick);
            }
        }
        // +04903: a building's greeting (DS:191F, cleared; DS:CB5E FFFFh meanwhile, DS:101C and DS:137E 0).
        if self.town.greeting != 0 {
            self.town.greeting = 0;
            self.greeting(tick);
        }
        // +0492C, then +05104.
        self.no_spells_icon();
        self.fog_layer(tick);
        self.weapon.follow_type(self.player.flags);
        // The weapon (ACD.EXE+038CE), after the slowing in the command keys.
        let mut capture = None;
        let mut broken = None;
        let mut blow_after = None;
        Fighter {
            weapon: &mut self.weapon,
            movement: &mut self.movement,
            player: &mut self.player,
            flags: &self.flags,
            actors: &mut self.actors,
            level: &mut self.level,
            map: self.map.as_deref_mut().unwrap_or(&mut []),
            creatures: self.creatures.as_deref_mut().unwrap_or(&mut []),
            hit_effects: &mut self.hit_effects,
            random: &mut self.random,
            played: &mut played,
            status: &mut self.spells.status,
            saved: &mut self.saved,
            effect: &mut self.effect,
            creature_segment: self.spells.creature_segment,
            interface_stale: &mut self.interface.stale,
            timers: &mut self.spells.timers,
            palace_jobs: &mut self.jobs.palace,
            status_line: &mut self.status,
            capture: &mut capture,
            broken: &mut broken,
            page_there: &mut self.creating.page_there,
            missiles: &mut self.missiles,
            moved: (self.moved.x, self.moved.z, self.moved.y),
            mouse_x: self.mouse.x,
            crime: &mut self.crime,
            enemies_in_use: self.counts.enemies_in_use,
            status_own: &mut self.status_own,
            clock: &self.clock,
            service: &mut self.town.service,
            faced: &mut self.view.faced,
            after: &mut blow_after,
        }
        .weapon(tick);
        // The weapon's sounds (play_sound), in its order.
        for (id, cell) in std::mem::take(&mut played) {
            self.play_sound(id, cell, tick);
        }
        match blow_after {
            // +03EBE, within the blow.
            Some(combat::BlowAfter::Crime) => self.crime(),
            // +03DCB, within the blow (after the weapon's picture, `Drawn::Weapon`): the wall bashed open acts as one
            // clicked (+043B1).
            Some(combat::BlowAfter::Opened) => {
                self.drawn.push(drawn::Drawn::Weapon);
                self.wall_bashed_open(tick);
            }
            None => {}
        }
        // A bow's arrow, in the view's lists as it flies (`+0FDEA`'s `+0BFC0`).
        if let Some(i) = self.missiles.launched.take() {
            let shown = self.missile_shown(i);
            self.shown.push(shown);
        }
        // +2AC2B, within the blow (+2AB8C): the weapon broken, its message, put away, its type again. An artifact's
        // box (+2AC30) goes over the weapon's picture, drawn before the blow (`Drawn::Weapon`).
        if let Some(at) = broken {
            self.drawn.push(drawn::Drawn::Weapon);
            self.item_breaks(tick, at, false);
        }
        // +2B1ED, within the blow (after the weapon's picture, `Drawn::Weapon`): a capture job's person beaten.
        if let Some(defender) = capture {
            self.drawn.push(drawn::Drawn::Weapon);
            self.person_captured(tick, defender);
        }
        // The keys carried are drawn next (ACD.EXE+04D2F).
        self.keys_drawn.clone_from(&self.player.keys);
        // The cell's message (ACD.EXE+00550, after the weapon): shown while its timer runs, which runs down
        // only away from its cell.
        self.message_shown = self.message.timer != 0;
        if self.message_shown && self.player.cell != self.message.cell && texts_count(tick) {
            self.message.timer -= 1;
        }
        // +0058D: the message a riddle's question (`riddle_text`): its answer asked after it (`+29852`), the pass
        // stopping in the editor's wait, and going on after it (`riddle_answered`).
        if self.message_shown && self.message.text == self.level.riddle.text {
            self.riddle_asked(tick);
            if self.riddle_poll(tick, true) {
                self.after_message(tick, drawn_map, drawn_floor);
                return;
            }
            self.status_shown = None;
            self.menu_shown = false;
            self.modal = Modal::Riddle;
            self.rest = Some(Rest { map: drawn_map, floor: drawn_floor, after_message: true, ..Rest::default() });
            return;
        }
        self.after_message(tick, drawn_map, drawn_floor);
    }

    /// command_keys after the cell's message (`+00550`): the status line, the crime's count, the hotkeys and the
    /// screens they open, then the rest of the pass.
    fn after_message(&mut self, tick: &Tick, drawn_map: Option<Vec<u16>>, drawn_floor: Option<Vec<u16>>) {
        // The status line's text (ACD.EXE+00511): drawn while its timer runs (the presentation's), counted down.
        self.status_shown = (self.status.timer != 0).then_some(self.status.text);
        // One shown until cleared (FFFEh, FFFDh) isn't there for so many passes: `input_frame` tells it by its count.
        if self.status.timer != 0 && (self.status.timer > 0xFF00 || texts_count(tick)) {
            self.status.timer -= 1;
        }
        self.speeds();
        // ACD.EXE+0494E: the crime's passes counted down (+03EFA).
        self.crime_countdown(tick);
        // The hotkeys (ACD.EXE+25520) and the keys after them, later in the command keys.
        self.devices_again(tick);
        let mut commands = Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        };
        let hotkey = commands.hotkeys(tick);
        // A bar button clicked as `input_frame` went on after a screen (`click_bar`): its hotkey, which came first.
        let hotkey = self.mouse.bar_key.take().unwrap_or(hotkey);
        self.menu_shown = hotkey == commands::Hotkey::Menu;
        self.picked_closed = false;
        let hotkeys_from = self.drawn.len();
        let screen = self.hotkey_screen(hotkey, tick);
        // A message box the hotkey showed came after the weapon's picture (`Drawn::Hotkeys`).
        if self.drawn[hotkeys_from.min(self.drawn.len())..].iter().any(|d| matches!(d, drawn::Drawn::TextBox { .. })) {
            self.drawn.insert(hotkeys_from, drawn::Drawn::Hotkeys);
        }
        // A screen opened: the pass waits in it, and goes on when it closes.
        if let Some(modal) = screen {
            self.modal = modal;
            self.rest = Some(Rest {
                map: drawn_map,
                floor: drawn_floor,
                after_pick: false,
                after_level_up: false,
                after_exit: false,
                from_bar: false,
                paused: None,
                leaves: None,
                after_message: false,
            });
            return;
        }
        self.rest_of_pass(tick, drawn_map, drawn_floor);
    }

    /// What a hotkey does (`hotkeys`, +25520, or a bar button's `click_bar`, +254DA): the screen it opens, which the
    /// pass waits in.
    fn hotkey_screen(&mut self, hotkey: commands::Hotkey, tick: &Tick) -> Option<Modal> {
        match hotkey {
            commands::Hotkey::Menu => {
                // `game_menu` (+25432): the automap's entry written first (`+24055`).
                self.write_automap_entry();
                Some(Modal::GameMenu)
            }
            commands::Hotkey::Sheet => (!self.open_sheet(tick)).then_some(Modal::Sheet),
            // automap_key (+2587A): the pointer taken off (+0541E) first; after the automap, pointer_drawn & FFFEh.
            commands::Hotkey::Automap => {
                self.drawn.push(drawn::Drawn::PointerOff);
                (!self.open_automap(tick)).then_some(Modal::Automap)
            }
            commands::Hotkey::Logbook => (!self.open_logbook(tick)).then_some(Modal::Logbook),
            commands::Hotkey::WorldMap => self.world_map_key(tick).then_some(Modal::WorldMap),
            commands::Hotkey::Status => {
                self.status(tick);
                None
            }
            commands::Hotkey::Rest => self.rest_key(tick).then_some(Modal::Camp),
            commands::Hotkey::Cast => self.cast_key(tick).then_some(Modal::Spells),
            commands::Hotkey::Steal => {
                // key_p (+25699): "Select target for pilfering..." (DS:5B5C) until cleared, and the next pick steals.
                self.status = Status::shown(0x5B5C, 0xFFFD);
                self.player.flags |= 1;
                None
            }
            commands::Hotkey::Use => self.use_key(tick).then_some(Modal::Spells),
            commands::Hotkey::None => None,
        }
    }
}

impl Arena {
    /// The clock and what its events see.
    fn calendar(&mut self) -> Calendar<'_> {
        let service_open = self.town.service != places::NO_SERVICE;
        Calendar {
            clock: &mut self.clock,
            player: &mut self.player,
            flags: &self.flags,
            level: &self.level,
            counts: &self.counts,
            actors: &self.actors,
            creatures: self.creatures.as_deref_mut().unwrap_or(&mut []),
            spell_timers: &mut self.spells.timers,
            interface_stale: &mut self.interface.stale,
            levels_gained: &mut self.levels_gained,
            service_open,
            random: &mut self.random,
            aura_chance: self.saved.engine_byte(0x01A4 + 0x60 + 4),
        }
    }

    /// `+0142D`: `minutes` game minutes, one at a time until the world loop is left (`world_flags` 80h): each a
    /// minute more (+01459), its date's parts that changed running their events in order (the day's, the hour's,
    /// the minute's: the hour's and the minute's rolling random encounters, `encounters.rs`), then the light's
    /// time and the week.
    /// True when a new level's screen waits (the minute's rest and the pass go on after it, `minute_resumed`).
    pub(crate) fn advance_minutes(&mut self, tick: &Tick, minutes: u32) -> bool {
        for _ in 0..minutes {
            if self.flags.world & 0x80 != 0 {
                return false;
            }
            for part in self.calendar().next_minute() {
                match part {
                    2 => self.day_event(tick),
                    3 => {
                        self.hour_jobs(tick);
                        if self.calendar().hour() {
                            self.encounter_roll(tick);
                        }
                    }
                    _ => {
                        // +01644: the spells' durations, the status effects (+2EE38), then the rest of the event.
                        self.calendar().minute_durations();
                        self.status_effects_step();
                        self.captured_spoken(tick);
                        self.zero_attributes();
                        self.captured_spoken(tick);
                        if !self.calendar().minute_event() {
                            // +26B50: the level-up, before the minute's rest.
                            let levels = std::mem::take(&mut self.levels_gained);
                            if self.level_gained(tick, levels) {
                                // Among several minutes the check runs only with `peaceful` 0, no enemy and not
                                // `player_state` & 20h: a camp's passes run with `peaceful` 1, a journey with the
                                // state's 20h, and a collapse's hour follows the minute's own check, which took the
                                // kill's flag. A tavern's room rested in until healed keeps `peaceful` as it was:
                                // a kill's last enemy, then the rest within the minute, shows the screen there.
                                if minutes > 1 {
                                    unported("a new level's screen in a tavern room's rest until healed (+15CBF)");
                                }
                                return true;
                            }
                        }
                        let (quest, roll) = self.minute_rest(tick);
                        self.minute_encounters(tick, quest, roll);
                    }
                }
            }
            self.calendar().after_minute();
        }
        false
    }

    /// The minute's encounters: the quests' (`+1A032`), and the random roll (`+1A1BA`).
    fn minute_encounters(&mut self, tick: &Tick, quest: bool, roll: bool) {
        if quest {
            self.encounter_quest(tick);
        }
        if roll {
            self.encounter_roll(tick);
        }
    }

    /// The minute's event after the level check: unless `player_state` & 20h, the fatigue (`+29012`, a collapse below
    /// 0); in water (`world_flags2` 10h without 4000h) 30 more (12 for race 7), each a collapse below 0, until the
    /// player is dead; then which random encounters it rolls.
    fn minute_rest(&mut self, tick: &Tick) -> (bool, bool) {
        if self.player.state & 0x20 != 0 {
            return (false, false);
        }
        if self.calendar().fatigue() {
            self.collapse(tick);
        }
        if self.flags.world2 & 0x10 != 0 && self.flags.world2 & 0x4000 == 0 {
            let more = if self.player.record.race == 7 { 12 } else { 30 };
            for _ in 0..more {
                if self.calendar().fatigue() {
                    self.collapse(tick);
                }
                if self.player.record.flags & 0x100 != 0 {
                    return (false, false);
                }
            }
        }
        self.calendar().minute_rolls()
    }

    /// After a new level's screen: the rest of its minute (`minute_rest`, its encounters, `after_minute`).
    fn minute_resumed(&mut self, tick: &Tick) {
        let (quest, roll) = self.minute_rest(tick);
        self.minute_encounters(tick, quest, roll);
        self.calendar().after_minute();
    }

    /// The screen a click on a person or a building's keeper left waiting: the main quest's favour's box first.
    fn screen_modal(&self) -> Modal {
        if self.quest.is_some() {
            Modal::Quest
        } else if self.ruler.is_some() {
            Modal::Ruler
        } else if self.tavern.is_some() {
            Modal::Tavern
        } else if self.temple.is_some() {
            Modal::Temple
        } else if self.guild.is_some() {
            Modal::Guild
        } else if self.talk.is_some() {
            Modal::Talk
        } else {
            Modal::Store
        }
    }

    /// A screen's wait for a click (`click` tick): one poll of `wait_for_click` (ACD.EXE+16F91), and what the
    /// screen does with a click; when it closes, the world's pass goes on after the hotkeys.
    fn click(&mut self, tick: &Tick) {
        // The load screen from the main menu: `world_setup` clears it once a game is read.
        let from_menu = self.player.state & 4 != 0;
        self.menu_shown = false;
        self.menu_pointer = None;
        self.menu_settings = None;
        self.picked_closed = false;
        (self.exit_closed, self.exit_from_bar) = (false, false);
        self.began = self.modal;
        let closed = match self.modal {
            Modal::GameMenu => self.game_menu_click(tick),
            Modal::Dropping => self.dropping_tick(tick),
            // The save and load screens' waits; ended, the button's carry closes the menu (+25A3C).
            Modal::Save => self.saving_tick(tick),
            Modal::Sheet => self.sheet_tick(tick),
            Modal::Automap => self.automap_tick(tick),
            Modal::Logbook => self.logbook_tick(tick),
            Modal::Spells => self.spell_list_tick(tick),
            Modal::Camp => self.camp_tick(tick),
            Modal::Store => self.store_tick(tick),
            Modal::Loot => self.loot_tick(tick),
            Modal::Tavern => self.tavern_tick(tick),
            Modal::Temple => self.temple_tick(tick),
            Modal::Guild => self.guild_tick(tick),
            Modal::Talk => self.talk_tick(tick),
            Modal::Quest => self.quest_tick(tick),
            Modal::Ruler => self.ruler_tick(tick),
            Modal::WorldMap => self.world_map_tick(tick),
            Modal::LevelUp => self.level_up_tick(tick),
            Modal::Riddle => self.riddle_tick(tick),
            Modal::World => {
                unported(
                    "a wait in a screen the port didn't open (a transplant at a screen's tick)",
                );
                false
            }
        };
        // The Esc that answered the menu's box or its save screen, still down, isn't pressed anew for the menu.
        if matches!(self.began, Modal::Dropping | Modal::Save)
            && !rrc_runtime::keeps("game_menu_ignores_escape")
            && let Some(seen) = actions::MENU.key().and_then(|key| self.keys.seen.get_mut(key))
        {
            *seen = 1;
        }
        // The main quest's favour's box opened in a screen's answer; answered, the screen that follows it.
        if !closed && self.quest.is_some() {
            self.modal = Modal::Quest;
        } else if !closed && self.modal == Modal::Quest {
            self.modal = self.screen_modal();
        }
        // A button opened the save screen, which waits; DROP TO DOS's box waits, and back to the menu after.
        if !closed && self.saving.is_some() {
            self.modal = Modal::Save;
        }
        if !closed && matches!(self.modal, Modal::GameMenu | Modal::Dropping) {
            self.modal = if self.dropping {
                Modal::Dropping
            } else {
                Modal::GameMenu
            };
        }
        if closed && from_menu {
            self.load_closed(tick);
            return;
        }
        if closed {
            self.modal = Modal::World;
            // The buttons a screen read (move_buttons) and the last pass's (buttons_before): kept, a button held as it
            // opened and let go in it is a release, a click, at the next pass's mouse_buttons (quirk
            // `screen_release_clicks`); fixed, the buttons as the screen left them are the last.
            if !rrc_runtime::keeps("screen_release_clicks") {
                self.mouse.before = self.movement.buttons;
            }
            self.mouse.pressed_at = None;
            let rest = self.rest.take().unwrap_or_default();
            // A game loaded: its level set up as one entered (`[CD42]`), then the pass goes on after the hotkeys.
            if std::mem::take(&mut self.loaded) {
                self.level_entered(tick);
                // world_loop entered again in the tick: its entry's view_clip (+0A28D) keeps the screen's clip the
                // level's interface left, and +0A2A0 puts it back.
                self.view_clip();
                self.clip = self.clip_kept.clone();
            }
            if rest.after_level_up {
                self.minute_resumed(tick);
                self.after_minute_pass(tick, rest.map, rest.floor);
            } else if rest.after_exit {
                (self.exit_closed, self.exit_from_bar) = (true, rest.from_bar);
                // `collide`'s next candidates (+0F4AC): one into the way out again opens the world map again; after
                // the last, the player where `collide` left it. After a journey none: the way out sets `world_flags`
                // 80h (+0459D), on which `collide` stops testing them (+0F4A4, +0F4B6, +0F4C8).
                if let Some((more, at, place)) = rest.leaves
                    && place == (self.location.province, self.location.id)
                {
                    if more > 0 {
                        self.exit_wall(places::Exit::Leave, tick);
                        if self.world_map.is_some() {
                            self.modal = Modal::WorldMap;
                            self.rest = Some(Rest { leaves: Some((more - 1, at, place)), ..rest });
                            return;
                        }
                    } else {
                        (self.player.position.x, self.player.position.y) = at;
                    }
                }
                let mut played = Vec::new();
                if let Some(paused) = rest.paused
                    && self.walk_resumed(paused, true, tick, &mut played, (&rest.map, &rest.floor))
                {
                    return;
                }
                if self.mouse.bar_key.is_some() {
                    unported(
                        "a bar button clicked as input_frame goes on after a screen: its screen at the command keys (ACD.EXE+254DA)",
                    );
                }
                self.after_input_frame(tick, None, played, rest.map, rest.floor);
            } else if rest.after_pick {
                self.picked_closed = true;
                self.after_pick(tick, rest.map, rest.floor);
            } else if rest.after_message {
                self.after_message(tick, rest.map, rest.floor);
            } else {
                self.rest_of_pass(tick, rest.map, rest.floor);
            }
        }
    }

    /// The load screen from the main menu ended (`+262D9`): a game read, `+0A232` set it up: `player_flags` |
    /// 4000h, `world_setup` (DS:BA76's), the level's INF (all in `read_slot`), the level entered (`[CD42]`), and
    /// world_loop from its top (`+0A2A3`). None read (cancelled, the load screen's carry at `+011A7`), the main menu's
    /// round again from `+010E2`, without the intro.
    pub(crate) fn load_closed(&mut self, tick: &Tick) {
        if self.town.weather == 0x82 {
            unported("the snow's flakes as a game read in the snow enters the world (ACD.EXE+0A49C's +0E322)");
        }
        self.modal = Modal::World;
        if !std::mem::take(&mut self.loaded) {
            self.main_menu_round(tick);
            return;
        }
        self.place_frames = places::LOADED_FRAMES.to_vec();
        self.level_entered(tick);
        // +0A261: +0A606, the kept clip (the view's, savegame_read's view_clip kept it) back over the screen's the
        // interface's drawing left.
        self.clip = self.clip_kept.clone();
        self.from_top(tick);
    }

    /// `+1730C`: a message box: drawn into the buffer (`text_box`, flags 4007h, padding 5) over what it keeps, the
    /// dissolve and the copy; its waits (`message_wait`); taken off, the dissolve, the copy.
    pub(crate) fn boxed_message(&mut self, tick: &Tick, text: Vec<u8>, look: (u32, interface::Tiles, u8)) {
        self.boxed_message_in(tick, text, look, interface::SCREEN_CLIP);
    }

    /// A step's sounds (`play_sound`), and among them the words of a capture a spell's harm made (`capture_words`):
    /// within the harm in the original (`+2B1ED`), after the sounds before it and before those after.
    pub(crate) fn step_sounds(&mut self, played: Vec<(u8, u16)>, tick: &Tick) {
        let at = self.capture_words.take().map(|at| at.min(played.len()));
        let (before, after) = played.split_at(at.unwrap_or(played.len()));
        for &(id, cell) in before {
            self.play_sound(id, cell, tick);
        }
        if at.is_some() {
            self.captured_words(tick);
        }
        for &(id, cell) in after {
            self.play_sound(id, cell, tick);
        }
    }

    /// The words of a capture a harm made in a step that plays no sound (`capture_words`), at its end.
    pub(crate) fn captured_spoken(&mut self, tick: &Tick) {
        if self.capture_words.take().is_some() {
            self.captured_words(tick);
        }
    }

    /// `boxed_message` from the world's pass: centred on the clip then (`clip_rect`): in the command keys the one
    /// view_clip kept (DS:BA58, `clip_kept`), the view's after a place left from inside move_player, the screen's after
    /// the interface was drawn again (notes/systems.md, "The drawing clip").
    pub(crate) fn boxed_message_over_view(&mut self, tick: &Tick, text: Vec<u8>, look: (u32, interface::Tiles, u8)) {
        let clip = self.clip_now();
        self.boxed_message_in(tick, text, look, clip);
    }

    /// view_clip (+0A5D1): the clip kept (DS:BA58), the view's rectangle made the clip.
    pub(crate) fn view_clip(&mut self) {
        self.clip_kept = self.clip.clone();
        self.clip = self.level.view_rect.clone();
    }

    /// The clip as a box's: x0, y0, x1, y1.
    pub(crate) fn clip_now(&self) -> [u16; 4] {
        let at = |i: usize| self.clip.get(i).copied().unwrap_or(interface::SCREEN_CLIP[i]);
        [at(0), at(1), at(2), at(3)]
    }

    /// +16167, +175A6: a question's box shown, the segment of the block that keeps what is under it (DOS's to give, hook
    /// `name`; played, one a run had) put in DS:1044.
    pub(crate) fn box_kept(&mut self, tick: &Tick, name: &str) {
        self.texts_first = tick.inputs.next_call(name).map_or(0x6B, |call| call.get("dx") as u8);
    }

    /// A text made in the buffer at DS:1044 (`texts_first`): its first byte, an empty one's NUL.
    pub(crate) fn texts_made(&mut self, text: &[u8]) {
        self.texts_first = text.first().copied().unwrap_or(0);
    }

    /// `boxed_message` centred on `clip`.
    pub(crate) fn boxed_message_in(
        &mut self,
        tick: &Tick,
        text: Vec<u8>,
        (font, tiles, colour): (u32, interface::Tiles, u8),
        clip: [u16; 4],
    ) {
        let flags = self.player.flags;
        Boxes { drawn: &mut self.drawn, waits: &mut self.message_waits, clip }.message(
            flags,
            (&mut self.mouse, &mut self.movement),
            tick,
            text,
            (font, tiles, colour),
        );
    }

    /// A screen's poll: the pointer drawn at the mouse over the buffer copied to the screen (`Drawn::PointerPoll`). A run
    /// of them leaves the screen as its last did, so it is kept as that one: a wait the port no longer follows can go
    /// round millions of times in a pass (`creation_tick`), each a copy of the screen to draw.
    pub(crate) fn pointer_polled(&mut self) {
        let (x, y) = (self.mouse.x, self.mouse.y);
        match self.drawn.last_mut() {
            Some(drawn::Drawn::PointerPoll(px, py)) => (*px, *py) = (x, y),
            _ => self.drawn.push(drawn::Drawn::PointerPoll(x, y)),
        }
    }

    /// A wait's round past its mouse read, the mouse at `at` before it: the rounds that drew the pointer there held
    /// their screen; the mouse moved after `rounds` of them or more (as many as take the display past 35 refreshes),
    /// the screen with the pointer there is a picture between ticks, drawn again and given (Rrecreate D269:
    /// `repairdear`'s tick 11, its list just opened, the tick its first poll's and the pointer then not drawn, the
    /// rounds with the pointer on NO 149 refreshes before the mouse moved). Then the pointer at the mouse.
    pub(crate) fn round_pointer(&mut self, at: (u16, u16), rounds: u16) {
        if (self.mouse.x, self.mouse.y) != at {
            if self.pointer_rounds >= rounds {
                self.drawn.push(drawn::Drawn::PointerPoll(at.0, at.1));
                self.drawn.push(drawn::Drawn::Held);
            }
            self.pointer_rounds = 0;
        }
        self.pointer_polled();
        self.pointer_rounds = self.pointer_rounds.saturating_add(1);
    }

    /// A screen of buttons' poll (`+077EC`), the pointer left in the buffer (`Drawn::PointerKept`); a run kept as its
    /// last, as `pointer_polled`'s.
    pub(crate) fn pointer_kept(&mut self) {
        let (x, y) = (self.mouse.x, self.mouse.y);
        match self.drawn.last_mut() {
            Some(drawn::Drawn::PointerKept(px, py)) => (*px, *py) = (x, y),
            _ => self.drawn.push(drawn::Drawn::PointerKept(x, y)),
        }
    }

    /// `+16937`: the buffer dissolved to the screen, unless `player_flags` & 2 (F4's pixelation off).
    pub(crate) fn dissolve(&mut self) {
        if transitions::pixelated(self.player.flags) {
            self.drawn.push(drawn::Drawn::Dissolve);
        }
    }

    /// `+16937` in a rectangle (x, y, width, height), unless `player_flags` & 2.
    pub(crate) fn dissolve_in(&mut self, rect: [u16; 4]) {
        if transitions::pixelated(self.player.flags) {
            self.drawn.push(drawn::Drawn::DissolveIn(rect));
        }
    }

    /// A `message` tick: a message box answered (a key, a click), the click's button taken as let go (the box's
    /// wait for its release) and the key queue emptied (`+07112`).
    fn message_answered(&mut self, tick: &Tick) {
        self.message_waits = self.message_waits.saturating_sub(1);
        self.mouse.update(&mut self.movement.buttons, tick);
        self.mouse.let_go(&mut self.movement.buttons, 0xFF);
        editor::empty_key_queue(tick);
        self.sounds.clear();
    }

    /// `+06BDE`: `n` retraces waited (the screen's 70 a second), which take time but change nothing.
    pub(crate) fn retraces(&mut self, n: u16) {
        self.waited = self.waited.saturating_add(n);
    }

    /// The sync point the pass waits at: where a live play's next tick is.
    pub(crate) fn waits_at(&self) -> &'static str {
        // Played live, a cinematic's frames: a wait of its own, which no recorded run has.
        if self.live_cinematic.is_some() {
            return "cinematic";
        }
        if self.live_story.is_some() {
            return "show";
        }
        if self.message_waits != 0 {
            return "message";
        }
        match (self.stage, self.modal) {
            (Stage::MainMenu, _) => "button_wait",
            (Stage::Creation, _) => self.creation_waits_at(),
            (Stage::Game, Modal::World) => "play",
            (Stage::Game, Modal::Save) => self.saving.as_ref().map_or("click", |s| s.wait.sync()),
            (Stage::Game, Modal::Sheet) => self.sheet_waits_at(),
            (Stage::Game, Modal::Automap) => self.automap_waits_at(),
            (Stage::Game, Modal::Logbook) => "logbook_wait",
            (Stage::Game, Modal::Spells) => "list_wait",
            (Stage::Game, Modal::Camp) => self.camp_waits_at(),
            (Stage::Game, Modal::Store) => self.store_waits_at(),
            (Stage::Game, Modal::Loot) => "list_wait",
            (Stage::Game, Modal::Tavern) => self.tavern_waits_at(),
            (Stage::Game, Modal::Temple) => self.temple_waits_at(),
            (Stage::Game, Modal::Guild) => self.guild_waits_at(),
            (Stage::Game, Modal::Talk) => self.talk_waits_at(),
            (Stage::Game, Modal::Quest) => "choice_wait",
            (Stage::Game, Modal::Ruler) => "choice_wait",
            (Stage::Game, Modal::WorldMap) => self.world_map_waits_at(),
            (Stage::Game, Modal::LevelUp) => "button_wait",
            (Stage::Game, Modal::GameMenu) => "click",
            (Stage::Game, Modal::Dropping) => "choice_wait",
            (Stage::Game, Modal::Riddle) => self.riddle_editor.as_ref().map_or("key", |r| r.wait.sync()),
        }
    }

    /// The pass arrived at a gated wait, having polled it `polled` times and gone round it `passed`: whether the tick
    /// is there (Rrecreate D138: `Gates::arrives`). Its gate says so; else, once the pass polled the wait, when the
    /// original went round no more (`Tick::spun`) and read nothing in a later round: a device's change after the
    /// pass's last read (a button let go while the pass waited) counts in Clockwork's gate only.
    fn arrives(&self, sync: &str, tick: &Tick, polled: u64, passed: u64) -> bool {
        let sources: Vec<&str> = gate_sources(sync).iter().map(String::as_str).collect();
        self.gates.arrives(sync, &sources, tick, polled, passed)
    }

    /// `+050B9`: in a town's level (location kind 4) with `loaded_flag_80` set (a house whose door was opened to enter
    /// it, `+040FD`), the keeper and the people taken out: each cell of the map whose high nibble is 8 (a flat's) and whose low byte is
    /// `keeper_flat` or one of the INF's `*ITEM 83` to `90` (DS:C987's 8, `level_creature_flats` from 51) emptied.
    fn house_emptied(&mut self) {
        if let Some(map) = self.map.as_deref_mut() {
            house_emptied_in(map, &self.level);
        }
    }

    /// A level entered, after its load or a game's (`[CD42]`'s `+0468B`): the start-up's flats but the last 16 (the
    /// hit effects') not solid to pass (their records' +3 | 4), a house's people taken out (`+050B9`), then `interface_redraw` (the
    /// world's setup set DS:0D39's bit 80h); then the location's own (outdoors, `+00390`; not ported); indoors,
    /// unless `player_flags` & 4000h, `walk_accel` 0 and the creatures' flats marked again (`+25EA0`).
    fn level_entered(&mut self, tick: &Tick) {
        // The load took the original's pass a second or so: what the world's keys read is after it.
        tick.inputs.worked();
        let start_flats = usize::from(self.level.flat_base.saturating_sub(16));
        for record in self.level.flats.chunks_exact_mut(5).take(start_flats) {
            record[3] |= 4;
        }
        if self.level.location_kind == 4 && self.games.loaded_80 != 0 {
            self.house_emptied();
        }
        self.interface_redraw(tick);
        let outdoors = self.flags.world & 4 != 0;
        if outdoors {
            // +046AF: the light by the hour, the sky's colours with it.
            self.light_by_hour();
        }
        // The screen while the level's first pass comes (its lists, its people's pictures): the interface, the view black.
        self.drawn.push(drawn::Drawn::Held);
        if outdoors {
            // In a town the buildings' list (+157FF: its grid made again from its seed, the counts of its services), the
            // day's jobs (+1AC98) and the town's song (+22E00), then the quests' records for this place (DS:0E6E).
            if self.flags.world2 & 0x200 != 0 {
                return;
            }
            self.town_lists();
            if self.player.flags & 0x4000 == 0 {
                self.jobs_of_the_day(tick);
                // What the pass loaded took its time before the song (Rrecreate D274).
                tick.inputs.worked();
                self.town_song(tick);
            }
            self.jobs_arrived();
            return;
        }
        if self.player.flags & 0x4000 != 0 {
            return;
        }
        // +0476F: inside, a crypt's (kind 8: `+05160`, its creatures' flats) and a palace's (`+0513A`: its ruler a
        // queen).
        if self.level.location_kind == 4 {
            match self.town.building {
                8 => self.crypt_flats_placed(),
                1 => self.palace_ruler(),
                _ => {}
            }
        }
        // +29C5C: a quest dungeon's level's texts and locks, kept in STATES.NN.
        self.quest_states_read();
        self.lights_from_map();
        self.movement.accel = 0;
        self.creature_flats_marked();
        self.dungeon_level_rest();
        // +047BC: in Summerset Isle's (province 4) main quest place of id 0 (the Crystal Tower), the automap's entry
        // again.
        if self.location.kind == 3 && self.location.id & 0x1F == 0 && self.location.province == 4 {
            self.automap_entry_again(tick);
        }
    }

    /// `+05160`, a crypt (building kind 8) entered: with the level's AUTOMAP key for the generator's seed (`+0386F`; the
    /// game's given back after), a draw below 1Eh (`+06EEE`) picks one of DS:8732's pairs: a count, and a creature's
    /// number (from 1, a byte less one) among the level's creature flats (DS:C954); then that many times a target
    /// (DS:C6E5) drawn below their count, again while it is FFFFh, gets that flat in the map (82h its high byte).
    fn crypt_flats_placed(&mut self) {
        let kept = self.random.seed;
        self.random.seed = self.automap_key();
        let k = u32::from(self.random.range(0, 0x1E));
        let pair = rrc_runtime::original::program().bytes(0x3BA00 + 0x8732 + 2 * k, 2);
        let (count, creature) = (pair[0], usize::from(pair[1].wrapping_sub(1)));
        self.random.seed = kept;
        let Some(&flat) = self.level.creature_flats.get(creature) else {
            unported("a crypt's creature past the level's flats (ACD.EXE+05185)");
            return;
        };
        if count == 0 || self.level.target_count == 0 {
            unported("a crypt's draw of no creatures or no targets (ACD.EXE+051B4: 65536 rounds, +06EEE: a division by 0)");
            return;
        }
        for _ in 0..count {
            let target = loop {
                let i = usize::from(self.random.range(0, u16::from(self.level.target_count)));
                let t = self.level.targets.get(i).copied().unwrap_or(0);
                if t != 0xFFFF {
                    break t;
                }
            };
            // +051A8: `add bl,bl`, the x doubled in a byte.
            let at = usize::from(target >> 8) * 0x80 + usize::from(target as u8 & 0x7F);
            if let Some(cell) = self.map.as_mut().and_then(|m| m.get_mut(at)) {
                *cell = 0x8200 | u16::from(flat);
            }
        }
    }

    /// `+0513A`, a palace entered: with the place's seed's low two bits 0 (DS:0A52, as `%t` takes a woman's title)
    /// every flat of the map's (its high nibble 8) with index 0, the king, made index 1, the queen.
    fn palace_ruler(&mut self) {
        if self.location.global.first().copied().unwrap_or(0) & 3 != 0 {
            return;
        }
        if let Some(map) = self.map.as_mut() {
            for w in map.iter_mut().take(0x4000) {
                if *w >> 12 == 8 && *w & 0xFF == 0 {
                    *w = (*w & 0xFF00) | 1;
                }
            }
        }
    }

    /// A dungeon's level entered (`+0468B`) or changed to (`+044D7`), from `+237D0`: a main quest dungeon's last
    /// level, `+1B8EC`, the treasure (`+24330`), the quest's flat (`+23ADC`), the floor's creatures' flats
    /// (`+047D7`).
    pub(crate) fn dungeon_level_rest(&mut self) {
        // +237D0: the last level of an artifact's errand's dungeon (the map's, DS:0FE2 and 0FE3; the artifact's, DS:0FE4
        // and 0FE5): its chest (+23851).
        if self.level.location_kind == 3
            && u16::from(self.level.number) == crate::header_word(&self.level, 19).wrapping_sub(1)
        {
            let q = &self.made.quest_places;
            let (id, province) = (self.location.id & 0x1F, self.location.province);
            if (province == q[1] && id == q[0]) || (province == q[3] && id == q[2]) {
                self.artifact_chest_put();
            }
        }
        // +1B8EC: input_flags and player_flags & FBFFh; a job's dungeon's last level, its monster or person
        // (`+1B919`).
        self.movement.input_flags &= 0xFBFF;
        self.player.flags &= 0xFBFF;
        if self.player.state & 0x4000 == 0
            && self.level.location_kind == 3
            && u16::from(self.level.number) + 1 == crate::header_word(&self.level, 19)
        {
            self.job_on_last_level();
        }
        // DS:4C91 FFh, the level's treasure (+24330).
        self.treasure_placed();
        self.quest_flat_cleared();
        self.creature_floor_flats_cleared();
    }

    /// `+23ADC`: in a main quest place (`location_type` 3, not province 8), the first cell (by rows of the level's
    /// width) whose word is the flat DS:C941 (the INF's 14th kind) | 8000h none, unless it is the staff's place's
    /// (DS:0F77's DS:80EC entry) and the place's id & 1Fh is 0 or DS:0F7D is 0.
    fn quest_flat_cleared(&mut self) {
        if self.location.kind != 3 || self.location.province == 8 {
            return;
        }
        let flat = self.level.flat_kinds.get(13).copied().unwrap_or(0xFF);
        let target = u16::from_le_bytes([flat, 0x80]);
        let (width, depth) = (
            usize::from(header_word(&self.level, 21)),
            usize::from(header_word(&self.level, 23)),
        );
        let Some(map) = self.map.as_ref() else { return };
        let found = (0..depth.min(128))
            .find_map(|row| (0..width.min(128)).map(|x| row * 128 + x).find(|&i| map[i] == target));
        let Some(at) = found else { return };
        let pieces = usize::from(self.quest_byte(0x0F77));
        let staff_province = rrc_runtime::original::program().bytes(0x3BA00 + 0x80EC + pieces as u32, 1)[0];
        if self.location.province == staff_province
            && (self.location.id & 0x1F == 0 || self.quest_byte(0x0F7D) == 0)
        {
            return;
        }
        if let Some(map) = self.map.as_mut() {
            map[at] = 0;
        }
    }

    /// `interface_redraw` (+04DD6) when DS:0D39 changed: the interface is drawn again (the presentation's, not
    /// yet), `player_flags` 2000h cleared and set again by the spells' icons (`+2973F`), a weapon of kind 6 put
    /// away, and the interface's layout taken (`+04F1B`, DS:883E): the view's rectangle, the mouse at the view's
    /// middle (DS:C3D6) at the layout's height, `world_flags` | 2000h.
    fn interface_redraw(&mut self, tick: &Tick) {
        // +04DE1: `interface_state` & 7Fh, as drawn.
        self.interface.stale = false;
        let drawn_before = self.player.flags & 8 != 0;
        self.player.flags |= 0x2000;
        // +04DFE: a bow's picture read again (`weapon_kind_follow` after its kind FFh: the bow again, its frame 0).
        if self.weapon.kind == 6 {
            self.weapon.kind = 0xFF;
            self.weapon.follow_type(self.player.flags);
        }
        // +04E1D: the screen's clip (+09A9C with 0, 0, 140h, C8h), left so.
        self.clip = screen_clip();
        let layout = rrc_runtime::original::program().u16s(INTERFACE_LAYOUT, 5);
        self.level.view_rect = layout[..4].to_vec();
        // +0A5F2, as the view is next drawn: its middle (`combat.rs` works it out), which a save holds.
        let middle = layout[0].wrapping_add(layout[2]) >> 1;
        self.saved.set_game_bytes(0xC3D6, &middle.to_le_bytes());
        self.mouse.set_bounds(tick, (0, 0), (0x135, 0xC8));
        self.mouse.x = layout[0].wrapping_add(layout[2]) >> 1;
        self.mouse.y = layout[4];
        self.flags.world |= 0x2000;
        // +04E34: the snow's flakes again.
        self.snow_set();
        self.player.flags &= !8;
        self.no_spells_icon();
        let _ = drawn_before;
        // The drawing (`drawn::Drawn::Interface`): the name's first word (`+1650C`), the status (`+04E81`: 0; 1 a
        // record's flags & 1, 2 with 2 or 20h, 3 its health at most a tenth of its most; 4 by +26AD0),
        // the portrait (the faces' file with DS:12BA 0).
        let r = &self.player.record;
        let name: Vec<u8> = (0x01AD..)
            .map(|at| self.saved.engine_byte(at))
            .take_while(|&b| b != 0 && b != b' ')
            .take(0x14)
            .collect();
        // +04E81's icon: 4 when `+26AD0` sets its carry (a status record kept on the player, DS:0660's 16 of 3Ch, and the
        // player with none of flags 1, 2, 20h; or its flags2 or shield not 0); 1 with flags 1; 2 with 2 or 20h; 3 its
        // health at most a tenth of its most.
        let mut status = 0;
        let held = self.spells.status.chunks_exact(0x3C).take(16).any(|s| {
            u16::from_le_bytes([s[0x28], s[0x29]]) == 0x01A4 && s[0x3B] != 0xFF
        });
        if (held && r.flags & 0x23 == 0) || r.flags2 != 0 || r.shield != 0 {
            status = 4;
        }
        if r.flags & 1 != 0 {
            status = 1;
        }
        if r.flags & 0x22 != 0 {
            status = 2;
        }
        if r.hp <= r.max_hp / 10 {
            status = 3;
        }
        // +1650C: the name copied to DS:1044, ended at its first space.
        let first = name.first().copied().unwrap_or(0);
        let mut figure = self.figure();
        if let Some(dot) = figure.faces.find('.') {
            figure.faces.replace_range(dot - 2..dot - 1, "0");
        }
        let most_fatigue = (u16::from(r.attributes[0]) + u16::from(r.attributes[5])) << 6;
        self.drawn.extend([
            drawn::Drawn::PointerOff,
            drawn::Drawn::Interface {
                no_spells: self.player.record.class & 0x20 == 0,
                name,
                status,
                faces: figure.faces,
                face: figure.face,
                gauges: [
                    r.hp,
                    r.max_hp,
                    r.stamina,
                    most_fatigue,
                    r.magic,
                    r.max_magic,
                ],
            },
        ]);
        self.texts_first = first;
    }

    /// `+05104` (`fog_layer`): with the fog's second flag (DS:0F81 & 2) and `world_flags` without 8000h, the drift
    /// 4 more each way, FOG.TXT read into its EMS context while DS:837A is FFFFh (`+2CB48`), and the fog over the view
    /// (`+2CB48`, `+2B394`: the presentation's, by what they read here; `fog`), with the light tables' segment's
    /// table FFh as the run held it (hook `fog_far_table`).
    fn fog_layer(&mut self, tick: &Tick) {
        if self.town.fog & 2 == 0 || self.flags.world & 0x8000 != 0 {
            return;
        }
        for d in &mut self.town.fog_drift {
            *d = d.wrapping_add(4);
        }
        // +2CB4C: with DS:837A FFFFh, FOG.TXT read into EMS again (E000:4000), over what `mark_seen` raised.
        if self.town.fog_texture != fog::CONTEXT {
            self.town.fog_head.clear();
        }
        self.town.fog_texture = fog::CONTEXT;
        self.fog_drawn = Some(fog::Layer {
            angle: self.player.angle,
            moved: (self.moved.x, self.moved.y),
            drift: self.town.fog_drift,
            far: tick.inputs.next_call("fog_far_table").map(|c| c.memory().to_vec()),
            head: self.town.fog_head.clone(),
        });
    }

    /// `+295DA`: `player_flags` 8 for a class that casts no spells (the record's +5 without 20h), its icon drawn
    /// (the presentation's) as it is set.
    fn no_spells_icon(&mut self) {
        if self.player.record.class & 0x20 == 0 {
            self.player.flags |= 8;
        }
    }

    /// The world's pass after the hotkeys: the keys after them, the pick, the game's minute, to the wait.
    fn rest_of_pass(
        &mut self,
        tick: &Tick,
        drawn_map: Option<Vec<u16>>,
        drawn_floor: Option<Vec<u16>>,
    ) {
        let mut commands = Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        };
        // +04957: the compass, the presentation's.
        self.drawn.push(drawn::Drawn::Compass);
        let (where_, mode) = commands.function_keys(tick, &mut self.shake.options);
        if where_ {
            self.position_told();
        }
        if let Some(mode) = mode {
            // +049B6: the mode's name (+16EDF: the n-th text from DS:8816) in the status line for 10 passes.
            let at = crate::texts::nth_place(0x3BA00 + 0x8816, usize::from(mode)) - 0x3BA00;
            self.status = Status::shown(at as u16, 0x0A);
        }
        // What the view's pick is acted on (ACD.EXE+1F4AC).
        let pick = self.view.pick;
        if (clicks::ENEMIES..clicks::ACTORS_END).contains(&pick) {
            // A body's list stops the pass there.
            if self.creature_picked(pick, tick) {
                self.modal = Modal::Loot;
                self.rest = Some(Rest {
                    map: drawn_map,
                    floor: drawn_floor,
                    after_pick: true,
                    after_level_up: false,
                    after_exit: false,
                    from_bar: false,
                    paused: None,
                    leaves: None,
                    after_message: false,
                });
                return;
            }
        } else {
            let (mut pile, mut chest, mut errand) = (None, None, None);
            let mut past_errand = false;
            let mut errand_waits = false;
            let npc = loop {
                let clip = self.clip_now();
                let npc = Picking {
                    boxes: Boxes { drawn: &mut self.drawn, waits: &mut self.message_waits, clip },
                    pile: &mut pile,
                    chest: &mut chest,
                    errand: &mut errand,
                    past_errand,
                    view: &mut self.view,
                    picked: &mut self.picked,
                    player: &mut self.player,
                    flags: &self.flags,
                    level: &mut self.level,
                    map: self.map.as_deref_mut().unwrap_or(&mut []),
                    floor: self.floor.as_deref_mut().unwrap_or(&mut []),
                    mouse: &mut self.mouse,
                    movement: &mut self.movement,
                    moved: (self.moved.x, self.moved.y),
                    formatted: &mut self.formatted,
                    loot_kind: &mut self.loot_kind,
                    status: &mut self.status,
                }
                .act_on_pick(tick);
                // +299C7: the INF's ninth flat kind, `+23873` (the artifact's errand's chest); none, the pick on at
                // +29AAB as any other flat's.
                if let Some(cell) = errand.take() {
                    match self.artifact_chest_opened(tick, cell) {
                        Some(waits) => errand_waits = waits,
                        None => {
                            past_errand = true;
                            continue;
                        }
                    }
                }
                break npc;
            };
            // +299D5: the Oghma Infinium's level screen stops the pass there.
            if errand_waits || chest.is_some_and(|cell| self.chest_clicked(tick, cell)) {
                // The view the pass drew had the chest its pick took off: the cells changed since, as the pass's end
                // keeps them (`after_minute_pass`), with the level written away (+0A611).
                let level_up = self.level_up.as_ref();
                self.seen.map = changed(&drawn_map, level_up.map_or(&self.map, |l| &l.map));
                self.seen.floor = changed(&drawn_floor, level_up.map_or(&self.floor, |l| &l.floor));
                self.seen.map2 = self
                    .map2_drawn
                    .take()
                    .map_or_else(Vec::new, |drawn| changed(&drawn, level_up.map_or(&self.map2, |l| &l.map2)));
                self.modal = Modal::LevelUp;
                self.rest = Some(Rest {
                    map: drawn_map,
                    floor: drawn_floor,
                    after_pick: true,
                    after_level_up: false,
                    after_exit: false,
                    from_bar: false,
                    paused: None,
                    leaves: None,
                    after_message: false,
                });
                return;
            }
            // +29B1C: a pile's list stops the pass there.
            if let Some((kind, cell)) = pile
                && self.pile_clicked(kind, cell, tick)
            {
                self.modal = Modal::Loot;
                self.rest = Some(Rest {
                    map: drawn_map,
                    floor: drawn_floor,
                    after_pick: true,
                    after_level_up: false,
                    after_exit: false,
                    from_bar: false,
                    paused: None,
                    leaves: None,
                    after_message: false,
                });
                return;
            }
            // +1F531: a flat or an NPC the pick didn't take; a service's screen stops the pass there.
            if npc && self.npc_clicked(tick) {
                self.modal = self.screen_modal();
                self.rest = Some(Rest {
                    map: drawn_map,
                    floor: drawn_floor,
                    after_pick: true,
                    after_level_up: false,
                    after_exit: false,
                    from_bar: false,
                    paused: None,
                    leaves: None,
                    after_message: false,
                });
                return;
            }
        }
        self.after_pick(tick, drawn_map, drawn_floor);
    }

    /// The world's pass after the view's pick (`+1F4AC`'s return): the cells seen, the held keys, the game's minute,
    /// to the wait.
    fn after_pick(&mut self, tick: &Tick, drawn_map: Option<Vec<u16>>, drawn_floor: Option<Vec<u16>>) {
        // +049D6: the cells around the view marked seen.
        self.mark_seen();
        self.holiday_told(tick);
        Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        }
        .held_keys(tick);
        self.citizens_again();
        self.arrival_told(tick);
        self.cheat_keys(tick);
        // +04B84 (+00390): indoors, the view's light levels 14, 13, 14; outdoors by the time of day; +04C7E
        // (+22D68): the sky's colours' file.
        self.light_by_hour();
        // +04B87: a job's monster sensed.
        self.job_monster_sensed(tick);
        self.sky_colours();
        // The game's minute (ACD.EXE+04BB9), later in the command keys.
        if self.calendar().minute_due(tick) && self.advance_minutes(tick, 1) {
            self.modal = Modal::LevelUp;
            self.rest = Some(Rest {
                map: drawn_map,
                floor: drawn_floor,
                after_pick: false,
                after_level_up: true,
                after_exit: false,
                from_bar: false,
                paused: None,
                leaves: None,
                after_message: false,
            });
            return;
        }
        self.after_minute_pass(tick, drawn_map, drawn_floor);
    }

    /// The world's pass after the game's minute: the shake, the interface, to the wait.
    fn after_minute_pass(&mut self, tick: &Tick, drawn_map: Option<Vec<u16>>, drawn_floor: Option<Vec<u16>>) {
        self.missiles.lights_quiet();
        // +04CC0: the view's distance the detail, each pass (a game loaded with another detail has it from its first;
        // Rrecreate D198's plays found it).
        self.sight.distance = self.settings.detail;
        self.hatched = self.shake.advance(self.flags.world2);
        // +05011 (+04C7B): the effect's text while no cell message shows: drawn (the presentation's) and counted down,
        // its 35 bytes cleared at 0 (+05065).
        self.effect_shown = None;
        if self.message.timer == 0 && self.effect.text.first().is_some_and(|&b| b != 0) {
            let end = self.effect.text.iter().position(|&b| b == 0).unwrap_or(self.effect.text.len());
            self.effect_shown = Some(self.effect.text[..end].to_vec());
            if texts_count(tick) {
                self.effect.timer = self.effect.timer.wrapping_sub(1);
                if self.effect.timer == 0 {
                    self.effect.text.iter_mut().for_each(|b| *b = 0);
                }
            }
        }
        // +04C83: the interface drawn again if a screen closed over it.
        if std::mem::take(&mut self.interface.stale) {
            self.interface_redraw(tick);
        }
        // +04CE1: `player_flags` & FDFFh (a creature's flat drawn on a job's monster's level, `+25F32`).
        self.player.flags &= 0xFDFF;
        Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        }
        .speed_wait(&mut self.clock.pass_start);
        // +0A3F9 (+0A5D1): the clip the command keys left kept (DS:BA58), the view's rectangle the clip again, the
        // horizon its middle row (`bob_height`, which the walk's steps moved); +0A420 (+0A606): the kept clip back.
        self.view_clip();
        let rect = |i: usize| self.level.view_rect.get(i).copied().unwrap_or(0);
        self.steps.bob = rect(1).wrapping_add(rect(3)) >> 1;
        self.clip = self.clip_kept.clone();
        // World_loop clears the view's pick before the sync point (ACD.EXE+0A414).
        self.view.pick = 0;
        let map2 = self.map2_drawn.take().map_or_else(Vec::new, |drawn| changed(&drawn, &self.map2));
        self.seen = Seen {
            map: changed(&drawn_map, &self.map),
            floor: changed(&drawn_floor, &self.floor),
            map2,
            moving_lights: std::mem::take(&mut self.seen.moving_lights),
        };
        // The wait (ACD.EXE+0A428): once the count passed the pass's start, a second time a count later
        // unless world_flags2 & 0x400 (+0A439).
        if self.flags.world2 & 0x400 == 0 {
            self.clock.pass_start = self.clock.pass_start.wrapping_add(1);
        }
    }
}

/// The hit's shake: its table (`shake`: a DS offset, 0 none), its offset in it (`shake_step`), the view's
/// shift this pass (`view_shift`), and `options` (bits 1 and 2: F3's mode for a hit).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Shake {
    pub table: u16,
    pub step: u16,
    pub shift: i16,
    pub options: u8,
}

impl Shake {
    /// ACD.EXE+007F7, from a bite: unless one runs, a shake begins, the hard one's table for 15 or more.
    pub fn begin(&mut self, damage: u16) {
        if self.step == 0 {
            self.table = if damage >= 15 { 0x3C42 } else { 0x3C62 };
        }
    }

    /// command_keys after the game minute (ACD.EXE+04BD6): the view's shift cleared (unless `world_flags2` &
    /// 10h); a shake running steps to its next offset, 16 of them (its table in the program), the shift by
    /// F3's mode: 0 the offset, 1 the offset with Ã‚Â±1 doubled, 2 none: "Cross hatch.", the shake ends at once and
    /// its cross hatch is drawn over the view (`+04C03`, the presentation's: true returned).
    fn advance(&mut self, flags2: u16) -> bool {
        if flags2 & 0x10 == 0 {
            self.shift = 0;
        }
        if self.table == 0 {
            return false;
        }
        let mode = self.options >> 1;
        if mode == 2 {
            (self.table, self.step) = (0, 0xFFFF);
        }
        self.step = self.step.wrapping_add(1) & 0x0F;
        if self.step == 0 {
            self.table = 0;
            return mode == 2;
        }
        let at = 0x3BA00 + u32::from(self.table.wrapping_add(self.step << 1));
        let bytes = rrc_runtime::original::program().bytes(at, 2);
        let offset = i16::from_le_bytes([bytes[0], bytes[1]]);
        self.shift = match (mode, offset) {
            (0, _) => offset,
            (1, 1) => 2,
            (1, -1) => -2,
            (1, _) => offset,
            _ => 0,
        };
        false
    }
}

/// A record the renderer's lists hold, as the view draws it: its cell, the record, and an enemy's race (its
/// pictures').
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Shown {
    pub cell: (u16, u16),
    pub record: Actor,
    pub race: u8,
    /// Whose record it is: an actor's or its hit effect's, by the actor's index; or a missile's by its place.
    pub effect: bool,
    #[serde(default)]
    pub missile: bool,
    pub index: usize,
    /// A person's attack's layer (`+01CB0`): which (1 its attack's, 2 its weapon's), its side and its place in
    /// DS:627C's list.
    #[serde(default)]
    pub layer: Option<(u8, u8, u8)>,
}

/// Cells a pass changed after its view drew them: (index, the value the view saw).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub map: Vec<(u16, u16)>,
    pub floor: Vec<(u16, u16)>,
    /// MAP2's, which the wilderness's chunks read at input_frame's end change (`+21B70`).
    #[serde(default)]
    pub map2: Vec<(u16, u16)>,
    /// `moving_lights` as the view drew with them.
    pub moving_lights: Vec<u16>,
}

impl Arena {
    /// A message box the actors' or the missiles' steps showed, over or (played live) waiting in them, came before the view
    /// (`Drawn::ViewNext`).
    pub(crate) fn boxed_before_view(&mut self) {
        let Some(from) = self.steps_from.take() else { return };
        if self.drawn[from.min(self.drawn.len())..].iter().any(|d| matches!(d, drawn::Drawn::TextBox { .. })) {
            self.drawn.push(drawn::Drawn::ViewNext);
        }
    }

    /// Played live, a pass stopped in its middle (a message box's wait): `seen` its own view's, as its end keeps them,
    /// and not the pass's before, which may have been another level's (the stairs taken in it).
    pub(crate) fn cells_seen(&mut self) {
        let Some(began) = self.view_cells.take() else { return };
        // The level written away while a screen is over it (+0A611).
        let level_up = self.level_up.as_ref().filter(|_| self.map.is_none());
        let map2 = self.map2_drawn.take();
        self.seen.map = changed(&began[0], level_up.map_or(&self.map, |l| &l.map));
        self.seen.floor = changed(&began[1], level_up.map_or(&self.floor, |l| &l.floor));
        self.seen.map2 = map2.map_or_else(Vec::new, |drawn| changed(&drawn, level_up.map_or(&self.map2, |l| &l.map2)));
    }
}

/// The cells of `after` that differ from `before`, with `before`'s values.
fn changed(before: &Option<Vec<u16>>, after: &Option<Vec<u16>>) -> Vec<(u16, u16)> {
    let (Some(before), Some(after)) = (before, after) else {
        return Vec::new();
    };
    before
        .iter()
        .zip(after)
        .enumerate()
        .filter(|(_, (b, a))| b != a)
        .map(|(i, (&b, _))| (i as u16, b))
        .collect()
}

/// `cells` with the ones a pass changed after its view drew them put back as the view saw them.
fn as_seen<'a>(cells: &'a Option<Vec<u16>>, seen: &[(u16, u16)]) -> std::borrow::Cow<'a, [u16]> {
    let cells = cells.as_deref().unwrap_or(&[]);
    if seen.is_empty() {
        return std::borrow::Cow::Borrowed(cells);
    }
    let mut cells = cells.to_vec();
    for &(i, old) in seen {
        if let Some(cell) = cells.get_mut(usize::from(i)) {
            *cell = old;
        }
    }
    std::borrow::Cow::Owned(cells)
}

/// What there is to draw (M6, Rrecreate D107): the level's cells as the pass's view saw them, the view's
/// state, and the camera (where the view is after the pass, which the next pass draws from).
#[derive(Clone)]
pub struct Scene<'a> {
    /// The light the view was drawn with.
    pub view_light: Option<(u16, Vec<u16>)>,
    /// The dark colours the view was drawn with.
    pub view_dark: Option<&'a [u8]>,
    /// The near lights as the view drew.
    pub view_near_lights: Option<(u16, Vec<u16>)>,
    /// The fog as the view's floor half began and whether the sky's task filled it.
    pub view_fog: Option<(bool, u8)>,
    /// The pass's records before the view's floor half and before its walls (`Arena::view_drawn`).
    pub view_drawn: Option<(usize, usize)>,
    /// With a noon light, the colour `+0A33E`'s sky task fills the rows above the horizon with.
    pub view_noon: Option<u8>,
    /// With a noon light, the sight its floor's half is drawn with and whether the pass put the fog on
    /// (`Arena::noon_before`).
    pub noon_before: Option<(&'a Sight, bool)>,
    /// On a noon-light level's first pass, what its walls and flats are drawn with: the fog `+0A33E`'s task put on
    /// after the floor's half (`+23576`: FOG.LGT's tables, its dark colours, the light the view's walks left).
    pub walls_lit: Option<(&'a Sight, Option<(u16, Vec<u16>)>)>,
    /// The horizon's pictures.
    pub horizon: &'a outdoors::Horizon,
    /// `world_flags` as the view was drawn.
    pub view_world: Option<u16>,
    /// The liquid seen as the pass began.
    pub view_liquid: Option<u8>,
    /// The liquid's animation in the pages as the view drew.
    pub liquid_pages: LiquidPages,
    /// And as the pass left them.
    pub liquid_pages_left: LiquidPages,
    /// The view's place as the world's pass began.
    pub view_camera: Option<view::Camera>,
    /// And between whole units, for a picture between two passes (`Screen::seen_from`): none in the game's own.
    pub finer: Option<finer::Finer>,
    /// Where such a picture has what is listed (`shown`), by its place there, and how much of its last step a door on its way is seen
    /// gone: none in the game's own.
    pub on_their_way: Option<(&'a [Option<[f64; 3]>], f64)>,
    /// `world_frame_count` as the view was drawn (an animated flat's frame by its low byte, the volcano's whole).
    pub view_frames: u16,
    /// What a mod shows in place of the animations' own pictures: none in the game's own.
    pub given: Option<&'a given::Given>,
    /// The effect's text this pass drew (+05011).
    pub effect: Option<Vec<u8>>,
    /// The hit's cross hatch this pass drew (`+04C03`).
    pub hatched: bool,
    /// The rest's text this pass drew (+15F99).
    pub rest: Option<Vec<u8>>,
    /// The fog layer this pass drew (`+05104`), by what it read.
    pub fog_layer: Option<fog::Layer>,
    /// The status's text this pass showed in its box (`key_s_action`), and whether it showed while waited on.
    pub status_box: Option<status::StatusBox>,
    pub status_held: bool,
    /// The planes' tables' height, angle and walls' height the view is drawn from.
    pub tables: Option<(i16, u16, u16)>,
    /// And the view's bottom less the bob they were built at (`Tables::built_rows`).
    pub tables_rows: Option<i16>,
    /// The builds since the view was drawn before (`Tables::drawn_builds`).
    pub table_builds: &'a [planes::Build],
    /// And the blocks allocated among them (`Tables::drawn_allocated`).
    pub table_allocated: Option<&'a (usize, Vec<u8>, Vec<u8>)>,
    pub map: std::borrow::Cow<'a, [u16]>,
    /// MAP2, a town's second layer.
    pub map2: std::borrow::Cow<'a, [u16]>,
    pub floor: std::borrow::Cow<'a, [u16]>,
    pub level: &'a Level,
    /// The town's climate's row and its weather: the people's pictures (`+017F9`).
    pub people: (u16, u8),
    /// `location_province` (DS:0A46): the citizens' skin (`+29439`).
    pub province: u8,
    pub sight: &'a Sight,
    pub flags: &'a Flags,
    pub camera: view::Camera,
    /// `player_angle` and `player_state` after the pass (the compass's).
    pub angle: u16,
    pub state: u16,
    /// The pointer the pass drew (`pointer`).
    pub pointer: &'a [u16],
    /// The game menu, when the pass showed it, and the settings it shows.
    pub menu_shown: bool,
    /// The pass went on after a screen the view's pick opened closed: no compass after it.
    pub after_pick: bool,
    /// The pass went on after the world map a quest dungeon's way out opened closed: its weapon after the screen.
    pub after_exit: bool,
    /// The screen that closed was a bar button's: the zones' pointer, drawn before it, isn't drawn again.
    pub after_bar: bool,
    pub settings: &'a Settings,
    /// The screen open after the pass (a click tick's pass polls it), and the one it began in.
    pub modal: Modal,
    pub began: Modal,
    /// The program's stage.
    pub stage: Stage,
    /// What the save screen drew in the pass, in order.
    pub drawn: &'a [drawn::Drawn],
    /// The player's gauges as the pass drew them: health, its most, fatigue, its most, magic, its most.
    pub gauges: [u16; 6],
    /// Whether the pass drew them (`input_frame` ran).
    pub gauges_drawn: bool,
    /// The place spell's clicks left as the pass showed them.
    pub place_clicks: [u16; 2],
    /// The snow's flakes as the pass drew them.
    pub flakes: &'a [(u16, u16, bool)],
    /// The rain's drops as the pass drew them.
    pub raindrops: &'a [(u16, u16)],
    /// The keys carried as the pass drew them.
    pub keys: &'a [u8],
    /// The companions' faces (DS:0FD5's eight slots, FFh none), which `+297E0` draws each pass.
    pub faces: [u8; 8],
    /// The records the renderer's lists held, and the people's pictures' names as the view drew them.
    pub shown: &'a [Shown],
    pub shown_people: &'a [String],
    /// What the mouse zones did with the pointer on the screen (`Mouse::bar`), and the mouse then.
    pub bar: (u8, u16, u16),
    /// The mouse as the zones put the pointer at it on the bar (`Mouse::bar_at`).
    pub bar_at: (u16, u16),
    /// Where the game menu's poll drew the pointer, when it did.
    pub menu_pointer: Option<(u16, u16)>,
    /// The weapon's picture the pass drew: its kind and frame.
    pub weapon: Option<(u8, u16)>,
    /// A rest's vision, played live, begun in the pass: it comes before the weapon and the view's copy.
    pub for_vision: bool,
    /// The weapon's page holds the boat's prow.
    pub prow: bool,
    /// A spell's hands this pass drew: its file and frame.
    pub hand: Option<(String, u8)>,
    /// `moving_lights`, as the view's lights.
    pub moving_lights: &'a [u16],
    /// `moving_walls`, as the view lights them.
    pub moving_walls: &'a [u16],
    /// The view's shift as it is copied to the screen (`view_shift`).
    pub view_shift: i16,
    /// `time_of_day` as the view was drawn (`view_time`): the sky's objects; the sky's dither when none was read since
    /// a transplant.
    pub time_of_day: u16,
    /// DS:3C89 as the view was drawn: the sky's dither's file read last.
    pub sky_dither: u16,
    /// `place_weather`, `place_latitude` and `day_cycle`: the sky's objects (`sky::Now`).
    pub sky_state: (u8, u16, u16),
    /// The sky's colours' file read last (its name's DS offset: 0 or FFFFh none) and its step (DS:3C8B): DS:43C0's
    /// block, which a star's test reads.
    pub sky_file: (u16, u16),
    /// The light tables are fog.lgt's: as the flags say (DS:0F81 or the INF's noon light | 80h, `+23576`) at a
    /// transplant from a start folder without the buffer; else the presentation's, by the reads (`Drawn::LightTables`).
    pub fog_tables: bool,
    /// The presentation's: the light tables are fog.lgt's as the view's floor half began, and as its walls did.
    pub floor_fog: bool,
    pub walls_fog: bool,
    /// What the view's walks began with (the last pass's last side).
    pub side_start: view::Side,
    /// The cell's message, when the pass showed it.
    pub message: Option<&'a Message>,
    /// The status line's text, when the pass drew it.
    pub status: Option<u16>,
    /// A status text not in the data segment: its offset, its bytes.
    pub status_own: (u16, Vec<u8>),
    /// The sounds the pass started, a cinematic's narration's first.
    pub sounds: &'a [sound::Started],
    pub narrated: &'a [sound::Started],
    /// A cinematic the pass played, its frames; the new game's story it showed, and whether a show plays on live
    /// after the pass (its steps at ticks of their own).
    pub cinematic: Option<&'a cinematic::Cinematic>,
    /// The one before it in the pass (`Arena::cinematic_first`).
    pub cinematic_first: Option<&'a cinematic::Cinematic>,
    pub story: Option<&'a story::Story>,
    pub pass_shows: &'a [story::PassShow],
    pub live_show: bool,
    /// Played live, the pass began a cinematic shown in its order (the Imperial palace's), its frames at its own wait's ticks.
    pub live_in_order: bool,
    /// The start-up's digital driver played its checks.
    pub digital_checked: bool,
    /// The start-up's music driver was detected (`+2FBAF`), which probes the mixer.
    pub music_detected: bool,
    /// A digital driver loaded (`+2FD54`: DS:8F62's memory, which `+23CEA` tests).
    pub digital: bool,

    /// The music driver's OPL writes in the pass.
    pub opl: &'a [(u16, u8)],
    /// The notes they are made of (Rrecreate D321).
    pub notes: &'a [[u8; 3]],
}

/// The status line's text the pass formats (`+1F4AC`, `+24DD1`: DS:7979).
pub(crate) const STATUS_FORMATTED: u16 = 0x7979;

/// DS:7979 (`status_formatted`), the 48 bytes before `bar_pointer_shown` (DS:79A9): a text formatted for the status line or a
/// message (`+08D14`, `+09CA0`) is written over its start with its NUL, what is past them as the texts before left
/// it (an automap note copies them, `+23FB3`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Formatted(pub Vec<u8>);

impl Default for Formatted {
    fn default() -> Self {
        Formatted(vec![0; Formatted::SIZE])
    }
}

impl Formatted {
    pub const SIZE: usize = 48;

    /// `text` and its NUL over the buffer's start.
    pub fn write(&mut self, text: &[u8]) {
        self.0.resize(Self::SIZE, 0);
        if text.len() >= Self::SIZE {
            unported("a text formatted past DS:7979's 48 bytes, over bar_pointer_shown and the program's texts");
        }
        for (at, &b) in self.0.iter_mut().zip(text.iter().chain([&0])) {
            *at = b;
        }
    }
}

impl Arena {
    /// `+04964`, F2: "Your position is %d, %d." (DS:8703) with `player_cell`'s x (its low byte halved) and y, formatted
    /// into DS:7979, in the status line for 0Fh passes.
    /// `+04B3A` to `+04B84`: Alt F5 held (`+1EC67`: DS:0AB2 FFh, the artifact's errand's 19 bytes from DS:0FDD
    /// cleared, DS:0FE4 FFh: no errand, the next rumor may begin one) and "Artifact Quest now possible." (DS:88F4) in
    /// the status line for 10 passes; with DS:8812 set the level's map drawn over the buffer (`+04F72`); B, Q and X
    /// held toggle DS:8812.
    fn cheat_keys(&mut self, tick: &Tick) {
        let (alt_f5, b_q_x) = Commands {
            keys: &mut self.keys,
            movement: &mut self.movement,
            mouse: &mut self.mouse,
            weapon: &mut self.weapon,
            player: &mut self.player,
            flags: &mut self.flags,
        }
        .cheat_keys(tick);
        if alt_f5 {
            self.saved.set_engine_byte(0x0AB2, 0xFF);
            for at in 0x0FDD..0x0FDD + 0x13 {
                self.saved.set_engine_byte(at, 0);
            }
            self.saved.set_engine_byte(0x0FE4, 0xFF);
            self.status = Status::shown(0x88F4, 0x0A);
        }
        if self.map_overlay != 0 {
            // +04F72: the map's 128 rows at x 80h down to 1 (a word 0 left, 8000h and up 68h, else 64h), the
            // moved position's cell in 0Dh, each actor in use (not +0Fh & 4000h) 61h: x from 4000h less its x.
            let actors = self
                .actors
                .iter()
                .take(0x17)
                .filter(|a| a.flags & 0x4000 == 0)
                .map(|a| (a.x, a.y))
                .collect();
            self.drawn.push(drawn::Drawn::MapOverlay {
                map: self.map.clone().unwrap_or_default(),
                player: (self.moved.x, self.moved.y),
                actors,
            });
        }
        if b_q_x {
            self.map_overlay ^= 0xFF;
        }
    }

    fn position_told(&mut self) {
        let (_, text) = self.position_text();
        self.status_formatted(text, 0x0F);
    }

    /// DS:8703's words before its first figure, and it with the player's cell.
    fn position_text(&self) -> (usize, Vec<u8>) {
        let (x, y) = ((self.player.cell as u8) >> 1, self.player.cell >> 8);
        let format = crate::choice::text(0x3BA00 + 0x8703);
        let words = format.iter().position(|&c| c == b'%').unwrap_or(format.len());
        let text =
            crate::status::sprintf(&format, &[crate::status::Arg::D(i16::from(x)), crate::status::Arg::D(y as i16)]);
        (words, text)
    }

    /// The settings' `position` (Rrecreate D314): the player's place in the status line through the world's next pass, but
    /// where a message of the game's is there. DS:7979 stays as the game's texts left it.
    pub(crate) fn position_kept(&mut self) {
        if self.stage != Stage::Game || self.waits_at() != "play" {
            return;
        }
        let (words, text) = self.position_text();
        let (at, shown) = &self.status_own;
        let own =
            self.status.text == STATUS_FORMATTED && *at == STATUS_FORMATTED && shown.get(..words) == text.get(..words);
        if self.status.timer == 0 || own {
            self.status_own = (STATUS_FORMATTED, text);
            self.status = Status::shown(STATUS_FORMATTED, 2);
        }
    }

    /// A text formatted into DS:7979 and shown in the status line for `timer` passes (`status_text` 7979h).
    pub(crate) fn status_formatted(&mut self, text: Vec<u8>, timer: u16) {
        self.formatted.write(&text);
        self.status_own = (STATUS_FORMATTED, text);
        self.status = Status::shown(STATUS_FORMATTED, timer);
    }
}

/// The boat's prow (DS:420F), which `boat_enter` reads into the weapon's page.
const PROW: &str = "boatprol.img";

/// `+1A48B`: a kind's pictures' name (DS:2DFE's, by its race, 2Ah taking 18h's) copied to DS:1044: its first byte.
pub(crate) fn creature_name_first(race: u8) -> u8 {
    let race = if race == 0x2A { 0x18 } else { race };
    texts::nth_text(CREATURE_NAMES, usize::from(race)).bytes().next().unwrap_or(0)
}

/// The creatures' pictures' names (DS:2DFE: an empty one, then by race), which `+1A452` picks.
const CREATURE_NAMES: u32 = 0x3E7FE;

/// The picture a listed record is drawn from, by name. A flat's number under `flat_base`: a start-up flat's
/// (the hit effects', `bloodexp.cfa`...). A creature's on the side it shows: the loaded kind's name
/// (`Level::creature_kind`, `+1A452`: by its race, 2Ah taking 18h's) with `@` its file's number (`+01A5C` reads the five sides' 1 to 5 into pages
/// from (+11h >> 1), and the sixth, the side 5 (`+0C1BB`), at 8000h in the page before). A person's (flags
/// without 8000h, `+0C1D0`): its picture (+11h) and its side, the pages `+017F9` read: from 34h a man's by the
/// climate's row (DS:620A's names by it over 4), or the people's walk once `+01AF9` read theirs; from 39h a woman's (DS:623D in the climate's row 4, DS:624A in the
/// weather 2, else DS:6231), `@` the side's file (1 to 5). None for a level's flat (the INF's).
fn listed_picture(
    shown: &Shown,
    level: &Level,
    people: &[String],
    (climate_row, weather): (u16, u8),
) -> Option<String> {
    if let Some((which, side, _)) = shown.layer {
        let name = people.get(usize::from(which));
        if name.is_none() && level.people_own {
            // The citizens' pictures over the people's (quirk load_citizens_over_guards): +01B7F takes the files
            // after the walk's from what is left behind the citizen's, a picture whose colours' count (+07988) runs
            // over the row builder's pointer (CS:789E): the original calls its own start and hangs.
            unported(
                "a person's attack's layer over the citizens' pictures (quirk load_citizens_over_guards): the \
                 original draws what is left of the people's files and goes astray",
            );
        } else if name.is_none() {
            unported("a person's attack's layer without the people's pictures' names (a transplant after +01AF9)");
        }
        return name.map(|n| people::sided(n, side));
    }
    let flat_base = level.flat_base;
    let r = &shown.record;
    if r.state & 0xC0 != 0xC0 {
        if u16::from(r.state) >= flat_base {
            return None;
        }
        return textures::start_flat(r.state);
    }
    if r.flags & 0x8000 == 0 {
        let side = r.state & 0x0F;
        let name = match r.picture {
            0x34 if !people.is_empty() => people[0].clone(),
            0x34 => texts::nth_text(0x3BA00 + 0x620A, usize::from(climate_row >> 2)),
            0x39 => women(climate_row, weather),
            _ => {
                unported("a person's picture other than the citizens' (+0C1D0: not 34h or 39h)");
                return None;
            }
        };
        if side > 4 {
            unported("a person's side past 4 (+0C1D0)");
            return None;
        }
        return Some(name.replace('@', &char::from(b'1' + side).to_string()));
    }
    if shown.race == 0 {
        return None;
    }
    let side = r.state & 0x0F;
    if side > 5 {
        unported("a creature's side past 5 (+0C1C8)");
        return None;
    }
    if level.citizens_over && side < 5 {
        // Quirk load_citizens_over_guards: the monster's five sides are in whole pages from 34h's (+0C1C8), the
        // citizens' in half ones: the men's from 34h, the women's from 39h; so its sides are the men's 1, 3 and 5
        // and the women's 2 and 4.
        let (men, file) = [(true, 0), (true, 2), (true, 4), (false, 1), (false, 3)][usize::from(side)];
        let name = if men {
            texts::nth_text(0x3BA00 + 0x620A, usize::from(climate_row >> 2))
        } else {
            women(climate_row, weather)
        };
        return Some(people::sided(&name, file));
    }
    let race = level.creature_kind.unwrap_or(shown.race);
    let race = if race == 0x2A { 0x18 } else { race };
    let list = rrc_runtime::original::program().bytes(CREATURE_NAMES, 400);
    let name = list.split(|&b| b == 0).nth(usize::from(race))?;
    let file = if side == 5 { b'6' } else { b'1' + side };
    Some(String::from_utf8_lossy(name).replace('@', &char::from(file).to_string()))
}

/// The citizens' women's pictures' name (`+01820`): the desert's (`climate_row` 4), the snow's (weather 2), else the
/// others'.
fn women(climate_row: u16, weather: u8) -> String {
    let at = match weather & 0x7F {
        _ if climate_row == 4 => 0x623D,
        2 => 0x624A,
        _ => 0x6231,
    };
    texts::nth_text(0x3BA00 + at, 0)
}

/// The view's rectangle (`view_rect`, the clip's while it draws).
fn view_clip(level: &Level) -> view::Clip {
    let rect = |i: usize| level.view_rect.get(i).copied().unwrap_or(0) as i16;
    view::Clip {
        left: rect(0),
        top: rect(1),
        right: rect(2),
        bottom: rect(3),
    }
}

/// The view's projection: the focal lengths (DS:CCF4), the centre (the rectangle's, plus DS:CB86's shift) and
/// the horizon (its middle row).
fn projection(level: &Level) -> view::Projection {
    let rect = |i: usize| level.view_rect.get(i).copied().unwrap_or(0);
    let program = rrc_runtime::original::program();
    let focal = program.i16s(FOCAL, 2);
    view::Projection {
        focal_x: focal[0],
        focal_y: focal[1],
        centre: ((rect(2).wrapping_add(rect(0)) >> 1)
            .wrapping_add(program.u16s(CENTRE_SHIFT, 1)[0])) as i16,
        horizon: (rect(3).wrapping_add(rect(1)) >> 1) as i16,
    }
}

/// What the view sees through, from `camera`: its projection and clip, its lights (+0E12E: the camera's,
/// then the level's near it), unlit with `world_flags` & 8000h, the textures' first page.
fn eye(
    level: &Level,
    sight: &Sight,
    flags: &Flags,
    moving: &[u16],
    camera: view::Camera,
) -> view::Eye<'static> {
    let levels = |i: usize| sight.light_levels.get(i).copied().unwrap_or(0);
    let lights = view::Lights {
        near: std::iter::once((camera.x, camera.y, sight.light_radius))
            .chain(
                sight
                    .near_lights
                    .chunks_exact(3)
                    .take(usize::from(sight.near_light_count.saturating_sub(1)))
                    .map(|l| (l[0] as i16, l[1] as i16, l[2])),
            )
            .collect(),
        // +0E106: the moving lights, in the order they're held.
        more: moving
            .chunks_exact(3)
            .filter(|l| l[0] != 0x8000)
            .map(|l| (l[0] as i16, l[1] as i16, l[2]))
            .collect(),
        most: levels(0),
        reaching: levels(1),
        dark: levels(2),
        behind: if flags.world & 4 != 0 { 2 } else { 8 },
    };
    view::Eye {
        camera,
        finer: None,
        sines: movement::sines(),
        projection: projection(level),
        clip: view_clip(level),
        lights,
        direction: 0,
        no_sides: false,
        unlit: flags.world & 0x8000 != 0,
        pages: first_page(),
        given_light: None,
    }
}

/// The cells the view walks: the map and floor, the level's sizes, heights and textures, the view's distance
/// and the world's flags.
fn view_cells<'a>(
    map: &'a [u16],
    map2: &'a [u16],
    floor: &'a [u16],
    level: &'a Level,
    sight: &Sight,
    flags: &Flags,
) -> view::Cells<'a> {
    view::Cells {
        map,
        map2,
        floor,
        width: header_word(level, 21),
        height: header_word(level, 23),
        wall_height: level.wall_height as i16,
        box_heights: &level.box_heights,
        box_caps: &level.box_caps,
        box_sides: &level.box_sides,
        floor_limit: level.floor_limit,
        chasm_walls: &level.chasm_walls,
        top_texture: level.top_texture,
        distance: sight.distance,
        flags: flags.world,
        flags2: flags.world2,
    }
}

/// A record of the renderer's lists, as the view's walk takes it, with its picture.
fn listed<'a>(shown: &Shown, picture: Option<&'a [u8]>) -> view::Listed<'a> {
    let r = &shown.record;
    view::Listed {
        cell: shown.cell,
        pointer: r.linked,
        at: (r.x as i16, r.z, r.y as i16),
        state: r.state,
        frame: r.frame,
        look: r.look,
        flags: r.flags,
        speed: r.speed,
        lateral: r.lateral,
        scale: r.scale,
        picture,
        address: record_address(shown),
        angle: r.angle,
        data: r.data,
        within: [0.0; 3],
        same_as: None,
    }
}

/// A listed record's place in the data segment: a missile's (DS:7DBC), a hit effect's (DS:5F6A), a person's
/// attack's layer's (DS:627C) or an actor's (DS:0AB3), 28 bytes a record.
fn record_address(shown: &Shown) -> u16 {
    if let Some((_, _, place)) = shown.layer {
        return 0x627C + 28 * u16::from(place);
    }
    let base: u16 = if shown.missile {
        0x7DBC
    } else if shown.effect {
        0x5F6A
    } else {
        0x0AB3
    };
    base.wrapping_add(28u16.wrapping_mul(shown.index as u16))
}

/// Each listing's earlier one of the same record (a missile's, an actor's, a hit effect's), the last before it.
fn link_same(shown: &[Shown], listed: &mut [view::Listed]) {
    for k in 0..listed.len().min(shown.len()) {
        let s = &shown[k];
        listed[k].same_as = (0..k).rev().find(|&j| {
            let t = &shown[j];
            (t.missile, t.effect, t.index, t.layer) == (s.missile, s.effect, s.index, s.layer)
        });
    }
}

/// `flat_frames`: 158 bytes, 0 until a flat's load writes one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FlatFrames(pub Vec<u8>);

impl Level {
    /// A flat's file loaded (`+0BF7D`): its frames into `flat_frames` at `at`. False past them.
    pub(crate) fn flat_loaded(&mut self, at: usize, name: &str) -> bool {
        self.flat_frames.0.resize(FLAT_FRAMES, 0);
        let Some(f) = self.flat_frames.0.get_mut(at) else { return false };
        let frames = flat_file_frames(name);
        *f = frames.unwrap_or(0);
        match frames {
            Some(_) => self.flats_without_file.remove(&(at as u8)),
            None => self.flats_without_file.insert(at as u8),
        };
        true
    }
}

impl Default for FlatFrames {
    fn default() -> Self {
        FlatFrames(vec![0; FLAT_FRAMES])
    }
}

/// `flat_frames`' size (`+0A46E`: 9Eh).
pub(crate) const FLAT_FRAMES: usize = 0x9E;

/// `+0BED8`'s frames of a flat's file: a DFA's first byte, a CFA's +0Bh | 80h, anything else 0 (by the extension's
/// first letter after the `.`).
fn flat_file_frames(name: &str) -> Option<u8> {
    let kind = name.rsplit_once('.').and_then(|(_, ext)| ext.as_bytes().first()).map(|b| b & 0xDF);
    // With no `.` in the name (`knight`, a person's flat) the kind is read past it, of what the name's buffer had before,
    // and the file isn't there: as a creature's, below.
    if kind.is_some() && !matches!(kind, Some(b'D' | b'C')) {
        return Some(0);
    }
    match crate::texts::game_file(name) {
        Ok(bytes) if kind == Some(b'D') => Some(bytes.first().copied().unwrap_or(0)),
        Ok(bytes) => Some(bytes.get(0x0B).copied().unwrap_or(0) | 0x80),
        // A creature's flat (`rat.dfa`) names no file there is: the original takes its allocation's first byte, the
        // heap as an earlier load left it (crypt: A7h). Changes nothing: those flats' cells take the wake hook and
        // aren't drawn as flats, so nothing reads it (`flats_without_file`, left out of the comparison). Its only readers are
        // view_flat_look's (`+0D1E1`, `+0D1E8`) for a flat drawn, never a creature's entry, the save included
        // (`rrc watch` of flat_frames with --reads in mainload, crypt and saveload: mainload's creatures are entries 80
        // to 87, its reads 28 to 76).
        Err(_) => None,
    }
}

/// A word of `level_header`.
pub(crate) fn header_word(level: &Level, at: usize) -> u16 {
    u16::from_le_bytes([
        level.header.get(at).copied().unwrap_or(0),
        level.header.get(at + 1).copied().unwrap_or(0),
    ])
}

impl rrc_runtime::present::Shows for Arena {
    type Scene<'a> = Scene<'a>;

    fn scene(&self) -> Scene<'_> {
        // The view's place as the pass left it, which the next draws from.
        let camera = view::Camera {
            x: self.moved.x as i16,
            z: self.moved.z,
            y: self.moved.y as i16,
            angle: self.player.angle,
        };
        let for_vision =
            self.live_cinematic.as_ref().is_some_and(|live| matches!(live.after, cinematic::After::Vision { .. }));
        Scene {
            map2: as_seen(
                match (&self.level_drawn, &self.sheet, &self.level_up, &self.world_map) {
                    (Some(d), ..) => &d.map2,
                    // Written away with the level while the screen shows (+0A611), as the map and the floor.
                    (None, Some(s), _, _) if self.map2.is_none() => &s.map2,
                    (None, _, Some(l), _) if self.map2.is_none() => &l.map2,
                    (None, _, _, Some(w)) if self.map2.is_none() => &w.map2,
                    _ => &self.map2,
                },
                &self.seen.map2,
            ),
            people: (self.town.climate_row, self.town.weather),
            province: self.location.province,
            // While the sheet or a level-up shows, the level is written away (+0A611): the view its opening pass drew had it.
            map: as_seen(
                match (&self.sheet, &self.level_up, &self.world_map) {
                    _ if self.level_drawn.is_some() => &self.level_drawn.as_ref().unwrap().map,
                    (Some(s), _, _) if self.map.is_none() => &s.map,
                    (_, Some(l), _) if self.map.is_none() => &l.map,
                    (_, _, Some(w)) if self.map.is_none() => &w.map,
                    _ => &self.map,
                },
                &self.seen.map,
            ),
            floor: as_seen(
                match (&self.sheet, &self.level_up, &self.world_map) {
                    _ if self.level_drawn.is_some() => &self.level_drawn.as_ref().unwrap().floor,
                    (Some(s), _, _) if self.floor.is_none() => &s.floor,
                    (_, Some(l), _) if self.floor.is_none() => &l.floor,
                    (_, _, Some(w)) if self.floor.is_none() => &w.floor,
                    _ => &self.floor,
                },
                &self.seen.floor,
            ),
            level: self.level_drawn.as_ref().map_or(&self.level, |d| &d.level),
            sight: &self.sight,
            flags: &self.flags,
            camera,
            view_camera: self.view_camera,
            finer: None,
            on_their_way: None,
            view_frames: self.clock.frames,
            given: None,
            view_light: self.view_light.clone(),
            view_dark: self.view_dark.as_deref(),
            view_near_lights: self.view_near_lights.clone(),
            view_fog: self.view_fog,
            view_drawn: self.view_drawn,
            view_noon: self.view_noon,
            noon_before: self.noon_before.as_ref().map(|(s, put)| (s, *put)),
            walls_lit: None,
            horizon: self.view_horizon.as_ref().unwrap_or(&self.town.horizon),
            view_world: self.view_world,
            view_liquid: self.view_liquid,
            liquid_pages: self.view_liquid_pages.unwrap_or(self.liquid_pages),
            liquid_pages_left: self.liquid_pages,
            tables: self.level_drawn.as_ref().map_or(&self.level, |d| &d.level).tables.drawn,
            tables_rows: self.level_drawn.as_ref().map_or(&self.level, |d| &d.level).tables.drawn_rows,
            table_builds: &self.level_drawn.as_ref().map_or(&self.level, |d| &d.level).tables.drawn_builds,
            table_allocated: self
                .level_drawn
                .as_ref()
                .map_or(&self.level, |d| &d.level)
                .tables
                .drawn_allocated
                .as_ref(),
            angle: self.player.angle,
            state: self.player.state,
            pointer: &self.mouse.pointer,
            menu_shown: self.menu_shown,
            after_pick: self.picked_closed,
            after_exit: self.exit_closed,
            after_bar: self.exit_from_bar,
            settings: self.menu_settings.as_ref().unwrap_or(&self.settings),
            modal: self.modal,
            began: self.began,
            stage: self.stage,
            drawn: &self.drawn,
            gauges: self.gauges,
            gauges_drawn: self.gauges_drawn,
            place_clicks: self.place_clicks,
            flakes: &self.flakes,
            raindrops: &self.raindrops,
            keys: &self.keys_drawn,
            faces: std::array::from_fn(|i| self.saved.engine_byte(0x0FD5 + i)),
            shown: &self.shown,
            shown_people: self.shown_people.as_deref().unwrap_or(&self.level.people_pictures),
            bar: (self.mouse.bar, self.mouse.x, self.mouse.y),
            bar_at: self.mouse.bar_at,
            menu_pointer: self.menu_pointer,
            weapon: self.weapon.drawn,
            prow: self.weapon.prow,
            for_vision,
            hand: self
                .weapon
                .hand_drawn
                .map(|f| (self.weapon.spell_hand.clone(), f)),
            moving_lights: &self.seen.moving_lights,
            moving_walls: self.view_walls.as_deref().unwrap_or(&self.view.moving_walls),
            view_shift: self.shake.shift,
            time_of_day: self.view_time.unwrap_or(self.clock.time_of_day),
            sky_dither: self.view_dither.unwrap_or(self.town.sky_dither),
            sky_state: (self.town.weather, self.town.latitude, self.clock.day_cycle),
            sky_file: self.view_sky_file.unwrap_or((self.town.sky_file, self.town.sky_step)),
            fog_tables: self.town.fog & 0x80 != 0
                || self.level_drawn.as_ref().map_or(&self.level, |d| &d.level).noon_light & 0x80 != 0,
            floor_fog: false,
            walls_fog: false,
            side_start: self.side_start,
            message: self.message_shown.then_some(&self.message),
            status: self.status_shown,
            effect: self.effect_shown.clone(),
            hatched: self.hatched,
            rest: self.rest_shown.clone(),
            fog_layer: self.fog_drawn.clone(),
            status_box: self.status_boxed.clone(),
            status_held: self.status_held,
            status_own: self.status_own.clone(),
            sounds: &self.sounds,
            narrated: &self.narrated,
            cinematic: self.cinematic.as_ref(),
            cinematic_first: self.cinematic_first.as_ref(),
            story: self.story.as_ref(),
            pass_shows: &self.pass_shows,
            live_show: self.live_story.is_some(),
            live_in_order: self.live_cinematic.as_ref().is_some_and(|l| l.cinematic.in_order),
            digital_checked: self.digital_checked,
            music_detected: self.music_driver.loaded(),
            digital: self.digital_loaded,
            opl: &self.music_driver.opl,
            notes: &self.music_driver.synth.notes,
        }
    }
}

impl Arena {
    /// play_sound (ACD.EXE+23BCA) from the pass: sound `id` at `cell`.
    /// `+03F7E` (command_keys): into the water or out of it, by `world_flags2` & 10h (the floor's, swimming) against
    /// `water_flags`. In: `water_flat`'s flats swapped for the next (`+03FD6`), the flags kept, and unless
    /// `player_flags` & 4 the splash (sound 17h at the player's cell, +03FBF). Out: `player_flags` & ~4, the swap back
    /// (`+03FC5`), the flags kept. A swap (`+03FE7`, none with `water_flat` FFh): each of MAP1's 4000h words that is
    /// a flat (its top four bits 8) numbered the one has its low byte made the other.
    fn water_step(&mut self, tick: &Tick) {
        let water = self.water_flat;
        let map = &mut self.map;
        let mut swap = |from: u8, to: u8| {
            if water == 0xFF {
                return;
            }
            for w in map.as_deref_mut().unwrap_or_default().iter_mut().take(0x4000) {
                if *w >> 12 == 8 && *w as u8 == from {
                    *w = (*w & 0xFF00) | u16::from(to);
                }
            }
        };
        if self.flags.world2 & 0x10 == 0 {
            // +03F86: out of the water, every pass.
            self.player.flags &= !4;
            if self.water_flags & 0x10 != 0 {
                swap(water.wrapping_add(1), water);
                self.water_flags = self.flags.world2;
            }
            return;
        }
        if self.water_flags & 0x10 != 0 {
            return;
        }
        swap(water, water.wrapping_add(1));
        self.water_flags = self.flags.world2;
        if self.player.flags & 4 == 0 {
            self.play_sound(0x17, self.player.cell, tick);
        }
    }

    fn play_sound(&mut self, id: u8, cell: u16, tick: &Tick) {
        let sounds = texts::level_sounds(self.level.inf_key());
        sound::Player {
            jumping: self.movement.jump != 0,
            record_flags2: self.player.record.flags2,
            world2: self.flags.world2,
            sounds,
            ambient: self.level.ambient_sound,
            player_cell: self.player.cell,
            sound_volume: self.settings.sound_volume,
            started: &mut self.sounds,
            pass_from: self.sounds_pass_from,
        }
        .play(id, cell, tick);
    }
}

/// The sheet's page's block and its arrows' column (`+12BFE`, `+12C35`).
const PAGE_BLOCK: [u16; 4] = [0, 0, 0xA7, 0x9F];
/// The equipment list's region (`+130CA`, `+13B02`).
const LIST_BLOCK: [u16; 4] = [0x0C, 0x2F, 0x92, 0x58];
/// The equipment page's message region (`+130F2`, `+13B7A`).
const MESSAGE_BLOCK: [u16; 4] = [0, 0x8F, 0xAB, 0x2C];
const ARROWS_BLOCK: [u16; 4] = [0x26, 0x30, 8, 0x48];
const HEAD_BLOCK: [u16; 4] = [0xDA, 0, 0x4A, 0x37];

/// The pairs of colours a list's tables swap (DS:3992: 4 of them, a byte each way).
const LIST_PAIRS: u32 = 0x3BA00 + 0x3992;

/// `+32072`: a list row's segments drawn by their codes, a segment at a time: one that starts with 9 has its x in the
/// three characters after it (`+052B6`: a number, a sign first), else the list's (its region's x); the scan for its
/// code starts a character in (+320B4), then 0Ah draws it at x + 1 (`+09E06`), 0Dh centred on x + half the list's width
/// (`+05364`; 0Dh 0Ah at x + 1), 8 ending at x + the width - 1 (`+09370`); 1 and a byte sets the colour, its stack
/// left a word up (quirk `list_row_colour_stack`; fixed, the segment before it dropped and the scan going on after
/// it). The last segment, to the NUL, is returned for the list's own draw at its x.
fn list_row_segments<'t>(
    font: &interface::Font,
    buffer: &mut [u8],
    text: &'t [u8],
    (list_x, width): (u16, u16),
    y: u16,
    colour: &mut u8,
) -> &'t [u8] {
    let colour_now = |c: &u8| *c;
    let mut at = 0;
    loop {
        let mut x = list_x;
        if text.get(at) == Some(&9) {
            x = row_number(text.get(at + 1..(at + 4).min(text.len())).unwrap_or(&[]));
            at += 4;
        }
        let start = at.min(text.len());
        let mut i = start;
        loop {
            i += 1;
            let Some(&code) = text.get(i) else {
                if start >= text.len() {
                    unported("a list row's codes read past its NUL (+320B4: the next row's)");
                }
                return &text[start..];
            };
            let segment = &text[start..i];
            match code {
                0 => return &text[start..i],
                1 if rrc_runtime::keeps("list_row_colour_stack") => {
                    unported("a list row's colour code (+320D1): the original's registers and return go astray");
                    return &[];
                }
                1 => {
                    *colour = text.get(i + 1).copied().unwrap_or(0);
                    at = i + 2;
                }
                0x0A => {
                    font.draw(buffer, segment, x.wrapping_add(1), y, colour_now(colour));
                    at = i + 1;
                }
                0x0D if text.get(i + 1) == Some(&0x0A) => {
                    font.draw(buffer, segment, x.wrapping_add(1), y, colour_now(colour));
                    at = i + 2;
                }
                0x0D => {
                    font.centred(buffer, segment, x.wrapping_add(width >> 1), y, colour_now(colour));
                    at = i + 1;
                }
                8 => {
                    font.right(buffer, segment, x.wrapping_add(width).wrapping_sub(1), y, colour_now(colour));
                    at = i + 1;
                }
                _ => continue,
            }
            break;
        }
    }
}

/// `+052BA`: a number from its characters: a `-` (negated) or `+` first, then decimal digits to the first that isn't one.
fn row_number(digits: &[u8]) -> u16 {
    let (negative, digits) = match digits.first() {
        Some(b'-') => (true, &digits[1..]),
        Some(b'+') => (false, &digits[1..]),
        _ => (false, digits),
    };
    let n = digits
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .fold(0u16, |n, &b| n.wrapping_mul(10).wrapping_add(u16::from(b - b'0')));
    if negative { n.wrapping_neg() } else { n }
}

/// A list's tables of colours (`+32472`, from the start-up with DS:3992's 4 pairs): each the colours as they
/// are, then for each pair (a, b) the selected row's (DS:B80E) a to b, and the arrows' (DS:B90E) b to a.
fn list_tables() -> ([u8; 256], [u8; 256]) {
    let mut highlight: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut normal = highlight;
    for pair in rrc_runtime::original::program()
        .bytes(LIST_PAIRS, 8)
        .chunks_exact(2)
    {
        highlight[usize::from(pair[0])] = pair[1];
        normal[usize::from(pair[1])] = pair[0];
    }
    (highlight, normal)
}

/// The view's focal lengths (DS:CCF4, CCF6) and its centre's shift (DS:CB86): nothing writes them.
const FOCAL: u32 = 0x486F4;
const CENTRE_SHIFT: u32 = 0x48586;
/// The textures' first EMS page (DS:C8F0), from which `+0AC13` counts a texture's page.
const FIRST_PAGE: u32 = 0x482F0;

/// DS:C8F0's value, the textures' first EMS context: nothing writes it.
fn first_page() -> u16 {
    u16::from(rrc_runtime::original::program().bytes(FIRST_PAGE, 1)[0])
}
/// How far past a near face's light its dither's second table is (DS:BA86, 1.25 levels): nothing writes it.
const DITHER: u16 = 0x140;

/// The bottom row of the clip a cinematic's frames are copied in (`+23090`: DS:A91A A7h).
const CINEMATIC_CLIP_BOTTOM: usize = 0xA7;

/// A cinematic as the presentation plays it: its FLC's player, the DAC's colours while it shows, the draw buffer its
/// frames are copied over and whether that is the screen (the narration there, `+2F75A`).
#[derive(Clone)]
pub struct Playing {
    pub player: flc_player::Player,
    pub dac: Vec<u8>,
    pub canvas: Vec<u8>,
    pub narrated: bool,
}

/// The screen (M6): the original's at the transplant, then the 3D view as the comparison names its parts
/// (`notes/view.md`), drawn into the off-screen buffer (DS:A900's segment) and its rectangle copied out.
#[derive(Clone, Default)]
pub struct Screen {
    /// The off-screen buffer: the whole screen.
    pub buffer: Vec<u8>,
    /// A cinematic as Arena's player plays it.
    pub cinematic: Option<Playing>,
    /// The story's FLC, across live ticks.
    pub story: Option<flc_player::Player>,
    /// The pictures the pass showed before its screen (Rrecreate D180, D205), as its drawing made them: a cinematic's,
    /// a show's, a fade's steps and a dissolve's.
    pub pending: Vec<rrc_runtime::present::Shown>,
    /// Where a pass played live stopped in its middle (`Drawn::Stops`): the screen there, and how many of `pending` were
    /// shown by then.
    pub stopped: Option<(rrc_runtime::present::Frame, usize)>,
    /// The dissolve's generator (DS:4B8E, `+169A5`): the program's initial value until it is given or first used.
    pub dissolve_seed: Option<u16>,
    /// A dissolve was the last drawn: the buffer copied after it ends it.
    pub dissolved: bool,
    /// The colour texts are drawn in (DS:9288), as the last text drawn set it: world_loop's 70h (`+0DF13`) and the
    /// gauges' (`+29116`) each pass, a text box's, the status line's second draw (9Fh); given at a transplant (none,
    /// 9Fh). The other texts' colours aren't followed.
    pub text_colour: Option<u8>,
    /// The box tiles current (DS:B038): as the last box drawn or `Drawn::Tiles` made them, given at a transplant by
    /// the set whose word holds its segment (none: a set the port doesn't know).
    pub box_tiles: Option<interface::Tiles>,
    /// The tiles of the pass's boxes drawn in those current (`CURRENT_TILES`), in order (`tiles_followed`).
    pub current_tiles: std::collections::VecDeque<interface::Tiles>,
    /// The level's textures, and the MIF they are for.
    pub textures: Option<(Vec<u8>, textures::Textures)>,
    /// A noon-light level's textures as its first pass's walls are drawn (`Scene::walls_lit`): as the light tables'
    /// buffer holds after the pass's reads.
    pub walls_textures: Option<(Vec<u8>, textures::Textures)>,
    /// Whether the light tables' buffer holds fog.lgt (`Drawn::LightTables`), so the block and the pages made from
    /// it: as the last pass left it, given at a transplant (`light_tables`); none, taken from the scene's flags.
    pub light_fog: Option<bool>,
    /// The camera the next pass draws from: the scene's as it begins; and the liquid seen then.
    pub camera: Option<view::Camera>,
    pub liquid: u8,
    /// The liquids' animations (water, lava), read when first shown, and the frame under the floor
    /// (`water_frame`, 0 to 4).
    pub animations: [Option<Vec<u8>>; 2],
    pub water_frame: u8,
    /// The liquid's pages as the original held them at a transplant (`liquid_pages`, with `liquid_context` 4), and
    /// the scene's pages then (`liquid_file`, the step not known): the frames come from them while the scene's pages
    /// stay as they were (their recolouring by a light step outdoors isn't to be known at a transplant).
    pub liquid_given: Option<(LiquidPages, Vec<u8>)>,
    /// The sky's rows outdoors (`+22C81`: dither.img before noon, dither2.img after; 100 rows of 8 bytes), read when
    /// first shown; and the one DS:CD04's segment holds (the last DS:3C89 named).
    pub dithers: [Option<Vec<u8>>; 2],
    pub dither_held: Option<usize>,
    /// The near face's first placed column's depth (DS:BAAA), which a face with none placed reuses.
    pub near_depth: i16,
    pub compass: Option<interface::Compass>,
    pub keys: Option<interface::KeyPictures>,
    pub menu: Option<interface::Menu>,
    pub slot_list: Option<interface::SlotList>,
    pub text_box: Option<interface::TextBox>,
    /// The text editor's box, while it edits, and its text and cursor as last drawn.
    pub edit_box: Option<interface::EditBox>,
    pub edited: (Vec<u8>, u16),
    /// `text_blink` (DS:A84C): the editor's polls, its cursor blinking each 8th; the view's last sprite's
    /// height sets it.
    pub text_blink: u16,
    /// The pointer drawn on the screen itself, over the bar.
    pub screen_pointer: interface::ScreenPointer,
    /// The text boxes by their tile sets, and the boxes a choice box drew with what was under them.
    pub text_boxes: std::collections::BTreeMap<u32, interface::TextBox>,
    pub kept: Vec<choice::Kept>,
    /// The fonts by their names' places; the buffer a list box kept whole, and its list's and bar's regions.
    pub fonts: std::collections::BTreeMap<u32, interface::Font>,
    pub whole: Vec<u8>,
    /// The screen and the palette a screen kept (`Drawn::KeepScreen`), and the palette the level kept as it was
    /// written away (`Drawn::LevelKept`).
    pub screen_kept: Option<(Vec<u8>, Vec<u8>)>,
    pub level_palette: Option<Vec<u8>>,
    /// EMS pages 0 to 3 as narrations read their chunks into them (`+2F98F`, each at the page's start): the level
    /// they were read in (its INF), each page's chunks in the order read by the narrations before the last shown, and
    /// that one (`Screen::narration_copied`).
    pub narration_read: (Vec<u8>, [Vec<String>; 4]),
    pub narration_last: Option<narration::Narration>,
    /// EMS contexts 0 to 3 (handle 1's pages 0 to 0Fh) where a narration's chunk copies from, 4E30h to FFDCh (the
    /// draw buffer's part), as levels' texture pages and narrations' reads before the current level's wrote them; none
    /// where the port doesn't know (`narration_window_0` to 3: given at a transplant).
    pub ems_windows: [Option<Vec<u8>>; 4],
    /// The textures' key (`Screen::textures`) last written into `ems_windows`.
    pub ems_textures: Option<Vec<u8>>,
    /// The buffer written to MENU.$$$ (`Drawn::MenuKept`).
    pub menu_kept: Vec<u8>,
    /// The buffer written to LOG.$$$ (`Drawn::LogKept`).
    pub log_kept: Vec<u8>,
    /// A spell's page's name's place (`Drawn::NameKept`).
    pub name_kept: Option<choice::Kept>,
    /// An effect's panel's place, size and pixels (`Drawn::PanelKept`).
    pub panel_kept: Option<((u16, u16), (u16, u16), choice::Kept)>,
    pub list_kept: Option<(choice::Kept, choice::Kept)>,
    /// The services' bar kept (`Drawn::BarKept`).
    pub bar_kept: Option<choice::Kept>,
    /// The sky's objects (`sky::Sky`), read at the first outdoor pass.
    pub sky: Option<sky::Sky>,
    /// FOG.TXT's words, read at the fog layer's first pass (`fog::texture`).
    pub fog_texture: Option<Vec<u16>>,
    /// DS:43C0's block (318h bytes, allocated at the game's start, `+22B6D`): the sky's colour file read last, as
    /// `interface::sky_table` makes it; given (`sky_block`), else none until a file is read into it.
    pub sky_block: Option<Vec<u8>>,
    /// DS:CCC2's block's 16th light table (+F00h): `+0AAA2` fills the 14th and 15th, the 16th keeps what the memory
    /// held before; a blended pixel of value 15 reads it (`+09546`). Given (`light_block_last`), else zeros.
    pub light_block_last: Option<Vec<u8>>,
    /// Whether the block's 14th table's first 16 entries are `dark_colours` (`Drawn::DarkTable`): given
    /// (`light_block_dark`, any of them not zero), else as `+0AAA2` makes them, zeros.
    pub light_dark_filled: bool,
    /// The block's 15th table (+E00h) as a blended creature's placing filled it, for the level it was filled in
    /// (its INF's key, empty for the level drawn next): `+0AAA2` makes it again, zeros and `dark_colours`, at a level's
    /// load, the fog's change and a game's read (`Drawn::DarkTable`). Given (`light_block_blend`), else as made.
    pub light_block_blend: Option<(Vec<u8>, Vec<u8>)>,
    /// The horizon's pictures as the original held them at a transplant (`outdoors::HorizonGiven`): drawn while the
    /// simulation holds the original's as ones it can't make again, dropped once it makes its own.
    pub horizon_given: Option<outdoors::HorizonGiven>,
    /// The floor's and the ceiling's tables as their memory holds them (`planes::Tables`): given
    /// (`floor_table_rows`, `ceiling_table_rows`), else zeros until built.
    pub plane_tables: std::cell::RefCell<planes::Tables>,
    /// What the given tables were built at (`planes::Planes::held_build`), once found: a transplant gives the
    /// tables' memory, not the height and angle of the build that wrote it.
    pub held_build: Option<Option<(i16, u16, u16)>>,

    /// The buffer under the text box drawn last.
    pub text_kept: Option<choice::Kept>,
    /// Whether the world's passes are drawn (not the menus' or the creation's screens).
    pub in_world: bool,
    /// A cinematic in the world's pass (the vision, `+1ECEF`, from the rest's): what it drew is drawn after the view.
    pub shown_in_pass: bool,
    /// What a pass drew after a message box's wait, until it is answered.
    pub after_wait: Vec<drawn::Drawn>,
    /// The sheet's page and its arrows' column as kept.
    pub page_kept: Option<choice::Kept>,
    pub arrows_kept: Option<choice::Kept>,
    pub head_kept: Option<choice::Kept>,
    /// The equipment page's message region as kept (`Drawn::KeepMessage`).
    pub message_region_kept: Option<choice::Kept>,
    /// The equipment list's region as kept (`Drawn::KeepList`).
    pub list_region_kept: Option<choice::Kept>,
    /// The game's pictures by name (the creatures' CFAs, the weapons'), read when first drawn.
    pub pictures: std::collections::BTreeMap<String, Vec<u8>>,
    /// What the automap's pointer was drawn over.
    pub automap_pointer: Option<choice::Kept>,
    /// A province's map as kept in page 4 (`Drawn::RegionsKept`).
    pub regions_kept: Option<Vec<u8>>,
}

impl rrc_runtime::present::Presentation<Arena> for Screen {
    const SOUNDS: bool = true;
    /// The digitized sounds and the music's OPL3.
    const SOUND_DEVICES: &'static [&'static str] = &["pcm", "opl", "mixer"];

    /// What the pass's view was made of (Rrecreate D275), which the original's took its time for.
    fn work(&mut self) -> Vec<(&'static str, u64)> {
        work::taken()
    }

    /// The pictures the pass showed before its screen, as `draw` (or `start`) made them (Rrecreate D205).
    fn between(&mut self, _: &str, _: &Scene, shown: &mut Vec<rrc_runtime::present::Shown>) {
        shown.append(&mut self.pending);
    }

    /// The sounds the pass started, at their VOCs' rates; from power-on, the start-up's: a digital driver's
    /// checks (`sound::driver_check`).
    fn sound(
        &mut self,
        pass: Option<&str>,
        scene: &Scene,
        sounds: &mut rrc_runtime::present::Sounds,
    ) {
        // The music driver's OPL writes in the pass (or the start-up's).
        sounds.opl.extend_from_slice(scene.opl);
        sounds.notes.extend_from_slice(scene.notes);
        if pass.is_none() {
            if scene.digital_checked {
                // +2FD54: the driver's detection (+10C13) and its set-up (+10C19) each probe the mixer and check it;
                // then the set-up's volume.
                for _ in 0..2 {
                    let (rate, samples) = sound::driver_check();
                    sounds.mixer.extend(sound::MIXER_PROBE);
                    sounds.mixer.extend(sound::mixer_writes(None));
                    sounds.pcm.push((rate, false));
                    sounds.samples.push(samples);
                }
                sounds.mixer.push(sound::DRIVER_VOLUME);
            }
            if scene.music_detected {
                sounds.mixer.extend(sound::MIXER_PROBE);
            }
            return;
        }
        // Without a digital driver no sample plays: `+23CEA` tests its memory (DS:8F64), and AIL's calls on the
        // handle none was given (DS:EB91 0) do nothing.
        if !scene.digital {
            return;
        }
        for started in scene.narrated.iter().chain(scene.sounds) {
            if started.cut {
                sounds.cut();
            }
            if let Some((rate, samples)) = sound::voice(&started.name) {
                sounds.mixer.extend(sound::mixer_writes(started.volume));
                sounds.pcm.push((*rate, false));
                sounds.samples.push(samples.clone());
                sounds.joined = started.joined;
            }
        }
    }

    /// From a transplant or a resume (D110): the off-screen buffer (`view_buffer`), the liquid's frame
    /// (`water_frame`) and the near face's kept depth (`near_face_depth`), the original's.
    fn given(&mut self, own: rrc_runtime::serde_json::Value) -> Result<(), String> {
        let bytes = |v: &rrc_runtime::serde_json::Value| -> Option<Vec<u8>> {
            v.as_array()?
                .iter()
                .map(|b| b.as_u64().map(|b| b as u8))
                .collect()
        };
        self.buffer = bytes(&own["view_buffer"]).ok_or("view_buffer: not bytes")?;
        self.water_frame = own["water_frame"]
            .as_u64()
            .ok_or("water_frame: not a number")? as u8;
        // Null where the original's EMS isn't the liquid's (another context than the one the item names).
        self.liquid_given = match (bytes(&own["liquid_pages"]), own["liquid_file"].as_u64()) {
            (Some(pages), Some(read)) if own["liquid_context"].as_u64() == Some(4) => {
                Some((LiquidPages { read: read as u16, step: None }, pages))
            }
            _ => None,
        };
        // Null in a start folder from before they were given.
        for (p, window) in self.ems_windows.iter_mut().enumerate() {
            *window = bytes(&own[format!("narration_window_{p}")]).filter(|w| w.len() == EMS_WINDOW.len());
        }
        self.ems_textures = None;
        self.text_blink = own["text_blink"]
            .as_u64()
            .ok_or("text_blink: not a number")? as u16;
        // Not given (a start folder from before it was): the program's initial value.
        self.dissolve_seed = own["dissolve_seed"].as_u64().map(|s| s as u16);
        self.text_colour = own["text_colour"].as_u64().map(|c| c as u8);
        // Null in a start folder from before it was given. The sets read at the start-up (DS:1034, 1036, 103A) are
        // never let go; DS:1038's, 1284's and A89C's are read for a screen and let go after it, their words left: a
        // segment two of those hold (spellmaker's tick 27: A89C's sppart given where 1038's parchment had been) is
        // said, and the first taken.
        self.box_tiles = own["box_tiles"].as_u64().and_then(|segment| {
            let sets = bytes(&own["tile_sets"]).filter(|s| s.len() >= 8)?;
            let word = |i: usize| u64::from(u16::from_le_bytes([sets[i * 2], sets[i * 2 + 1]]));
            let kept = [(0, interface::BRASS), (1, interface::MARBLE), (3, interface::MARBLE2)];
            if let Some(&(_, tiles)) = kept.iter().find(|&&(i, _)| word(i) == segment) {
                return Some(tiles);
            }
            let read = [
                (Some(word(2)), interface::PARCHMENT),
                (own["tile_set_spells"].as_u64(), interface::SPPARTS),
                (own["tile_set_spellmaker"].as_u64(), interface::SPPARTS),
            ];
            let mut held = read.iter().filter(|(w, _)| *w == Some(segment)).map(|&(_, t)| t);
            let first = held.next();
            if held.any(|t| Some(t) != first) {
                rrc_runtime::note(
                    "the tiles current at the transplant (DS:B038) are held by two sets' words: the first taken",
                );
            }
            first
        });
        // Null before the game's start allocates it.
        self.sky_block = bytes(&own["sky_block"]);
        // What is under the attributes' arrows (+12C35) and the page kept (+12BFE), which a page left undrawn puts back.
        self.arrows_kept = bytes(&own["arrows_under"]).map(|under| choice::Kept { rect: ARROWS_BLOCK, under });
        self.page_kept = bytes(&own["page_under"]).map(|under| choice::Kept { rect: PAGE_BLOCK, under });
        // Null while DS:CCC2 is (before a level's load allocates the block).
        self.light_block_last = bytes(&own["light_block_last"]);
        self.light_dark_filled = bytes(&own["light_block_dark"]).is_some_and(|b| b.iter().any(|&c| c != 0));
        // The light tables' buffer: fog.lgt's or not (null, a start folder from before it was given: the flags').
        self.light_fog = bytes(&own["light_tables"]).map(|b| textures::fog_tables_held(&b));
        self.light_block_blend = bytes(&own["light_block_blend"]).map(|b| (Vec::new(), b));
        // Null where the original's EMS isn't the horizon's (a start folder from before it was given, or another
        // context than the one the item names).
        self.horizon_given = match (
            bytes(&own["horizon_pictures"]),
            bytes(&own["horizon_cloud_places"]),
            bytes(&own["horizon_terrain_places"]),
        ) {
            (Some(pictures), Some(clouds), Some(terrain)) if own["horizon_context"].as_u64() == Some(0x0E) => {
                Some(outdoors::HorizonGiven { pictures, clouds, terrain })
            }
            _ => None,
        };
        // Null while the pointers are (before the start-up allocates the blocks).
        let tables = match (bytes(&own["floor_table_rows"]), bytes(&own["ceiling_table_rows"])) {
            (Some(floor), Some(ceiling)) => planes::Tables::from_bytes(&floor, &ceiling),
            _ => planes::Tables::default(),
        };
        self.plane_tables = std::cell::RefCell::new(tables);
        self.held_build = None;
        self.near_depth = own["near_face_depth"]
            .as_i64()
            .ok_or("near_face_depth: not a number")? as i16;
        let place = bytes(&own["screen_pointer"]).ok_or("screen_pointer: not bytes")?;
        let under = bytes(&own["pointer_under"]).ok_or("pointer_under: not bytes")?;
        let drawn = own["pointer_drawn"]
            .as_u64()
            .ok_or("pointer_drawn: not a number")?;
        let on_bar = own["bar_pointer_shown"]
            .as_u64()
            .ok_or("bar_pointer_shown: not a number")?;
        self.screen_pointer
            .given(&place, under, drawn & 1 != 0, on_bar != 0);
        Ok(())
    }

    /// From power-on, the start-up's pass showed the intro and drew the main menu; from a transplant, the screen is the
    /// original's.
    fn start(&mut self, scene: &Scene, frame: &mut rrc_runtime::present::Frame, given: bool) {
        self.pending.clear();
        if !given {
            // Mode 13h set, black, while the program loads what the intro opens with (the mode's own DAC values, which
            // nothing shows, aren't the port's).
            self.black_shown(frame);
            self.shows(scene, frame);
        } else if self.ems_windows.iter().any(Option::is_some) {
            // The windows given are EMS as it is, the level's texture pages in it.
            self.ems_textures = Some(textures_key(scene));
        }
        self.camera = Some(scene.camera);
        self.liquid = scene.sight.liquid;
        self.in_world = scene.stage == Stage::Game;
        if scene.stage == Stage::MainMenu {
            self.main_menu(scene, frame, false);
        }
    }

    /// The pass's screen: what it drew before a show or a cinematic played (`Drawn::Show`), the show's pictures, then
    /// the rest it drew (`draw_pass`).
    fn draw(&mut self, pass: &str, scene: &Scene, frame: &mut rrc_runtime::present::Frame) {
        self.pending.clear();
        self.stopped = None;
        self.draw_scene(pass, scene, frame);
        work::count(work::Kind::Listed, scene.shown.len());
        // A pass played live that stopped in its middle: the screen as it was there, the pictures to it.
        match self.stopped.take() {
            Some((then, pictures)) => {
                *frame = then;
                self.pending.truncate(pictures);
            }
            None if scene.drawn.contains(&drawn::Drawn::Stops) => {
                rrc_runtime::note("a pass stopped at a wait its drawing didn't come to");
            }
            None => {}
        }
    }
}

impl Screen {
    /// A pass drawn, from its first record to its screen (`Presentation::draw`).
    fn draw_scene(&mut self, pass: &str, scene: &Scene, frame: &mut rrc_runtime::present::Frame) {
        self.tiles_followed(scene.drawn);
        // The pages given at a transplant, while the scene's have stayed as they were then: one read or recoloured
        // since, even undrawn, holds the file's frames. Seen at every pass: a screen over the view lets the pages go
        // (`liquid_file` FFFFh) and the next view reads the same file again.
        if self
            .liquid_given
            .as_ref()
            .is_some_and(|(then, _)| ![scene.liquid_pages, scene.liquid_pages_left].iter().all(|p| p == then))
        {
            self.liquid_given = None;
        }
        let mut rest = scene.clone();
        // The light tables' buffer's file after the pass's reads before a point of it (`Drawn::LightTables`): the
        // view's floor half and walls are drawn through it as they began, the next pass from its end.
        let start = self.light_fog.unwrap_or(scene.fog_tables);
        let fog_at = |n: usize| {
            scene.drawn.iter().take(n).fold(start, |fog, d| match d {
                drawn::Drawn::LightTables { fog } => *fog,
                _ => fog,
            })
        };
        let end = fog_at(scene.drawn.len());
        let (floor, walls) = scene.view_drawn.map_or((end, end), |(f, w)| (fog_at(f), fog_at(w)));
        self.light_fog = Some(end);
        (rest.fog_tables, rest.floor_fog, rest.walls_fog) = (walls, floor, walls);
        // A cinematic played in a world pass's command keys (the vision, from the rest's pass): after the view the pass
        // drew, what it drew around it with the pass's own (`draw_pass`).
        self.shown_in_pass = pass == "play"
            && scene.stage == Stage::Game
            && self.in_world
            && scene.cinematic.is_some_and(|c| !c.in_order);
        let show_at = |drawn: &[drawn::Drawn]| drawn.iter().position(|d| matches!(d, drawn::Drawn::Show));
        if !scene.pass_shows.is_empty() {
            // Shows and cinematics in turn from the command keys after the compass (the main quest's ending, from a
            // pick): the pass as it drew to them, its view and its compass into the buffer, never copied (the screen
            // keeps the pass before's picture); then each at its own `Show`, what the pass drew before each first, the
            // screen as each left it; the rest of what the pass drew after them; then the pass's end over the buffer
            // they left: the faces, the pointer and the view's copy (+0A7B4).
            let first = show_at(scene.drawn).unwrap_or(scene.drawn.len());
            let compass = scene.drawn[..first].iter().position(|d| matches!(d, drawn::Drawn::Compass));
            let view_end = compass.map_or(0, |at| at + 1);
            let mut before = scene.clone();
            before.drawn = &scene.drawn[..view_end];
            before.pass_shows = &[];
            let mut unshown = frame.clone();
            let shown = self.pending.len();
            self.draw_pass(pass, &before, &mut unshown);
            self.pending.truncate(shown);
            let mut drawn = &scene.drawn[view_end..];
            for show in scene.pass_shows {
                let Some(at) = show_at(drawn) else { break };
                self.records(&drawn[..at], frame);
                drawn = &drawn[at + 1..];
                match show {
                    story::PassShow::Story(story) => {
                        let mut shown = std::mem::take(&mut self.pending);
                        self.story_shown(story, &mut shown, frame);
                        self.pending = shown;
                    }
                    story::PassShow::Cinematic(c) => self.cinematic_shown(c, scene, frame),
                }
            }
            self.records(drawn, frame);
            self.after_hotkeys(scene, frame, false);
            return;
        }
        if !self.shown_in_pass
            && !(scene.for_vision && pass == "play")
            && let Some(at) = show_at(scene.drawn)
        {
            // The player's death in a world pass: the pass ran on to its end before the loop over places' cinematic,
            // its input_frame drawing the gauges (`+290B8`, on the screen and in the buffer) as the pass found them
            // (a spell's harm before it: health below 0, drawn empty). No view is copied after. A death in the pass
            // before (a status effect's in the minute) leaves the loop at its top (+0A453): no gauges drawn.
            if pass == "play" && self.in_world && scene.gauges_drawn && scene.cinematic.is_some_and(|c| c.before_show) {
                if self.buffer.len() < view::WIDTH * 200 {
                    self.buffer.resize(view::WIDTH * 200, 0);
                }
                self.text_colour =
                    Some(interface::gauges(&mut self.buffer, &mut frame.pixels, &scene.gauges).unwrap_or(0x70));
            }
            self.records(&scene.drawn[..at], frame);
            rest.drawn = &scene.drawn[at + 1..];
            // A show's FLC and a cinematic in their pass's order (the Imperial palace's), each at its own `Show`: what
            // the pass drew between them after the first.
            if let (Some(story), Some(c)) = (scene.story, scene.cinematic)
                && c.in_order
                && let Some(next) = show_at(rest.drawn)
            {
                let mut shown = std::mem::take(&mut self.pending);
                self.story_shown(story, &mut shown, frame);
                self.pending = shown;
                self.records(&rest.drawn[..next], frame);
                rest.drawn = &rest.drawn[next + 1..];
                rest.story = None;
            }
        }
        let scene = &rest;
        self.shows(scene, frame);
        // Played live, the main menu's choice waits as the song is let go (`+2FE28`): what it drew by then.
        if scene.stage == Stage::MainMenu && matches!(scene.drawn.last(), Some(drawn::Drawn::Stops)) {
            self.records(scene.drawn, frame);
            return;
        }
        // Played live, a pass that stops as the Imperial palace's cinematic begins, its show's FLC over: what it drew after
        // it (the black screen kept), no view.
        if pass == "play" && scene.live_in_order && scene.story.is_some() {
            self.records(scene.drawn, frame);
            return;
        }
        // Played live, a show's step or a cinematic's frame at its own wait's tick (Rrecreate D176): its last picture
        // is the tick's screen, the ones before it the pass's (a fade's steps); a tick of its wait that showed nothing
        // new keeps the screen.
        // The cinematic of a death ended, the intro to begin: its last picture stays until the intro's first.
        if pass == "cinematic" && scene.live_show && scene.story.is_none() {
            return;
        }
        let live_show = scene.live_show && scene.story.is_some();
        if live_show || (pass == "cinematic" && scene.cinematic.is_some_and(|c| !c.ended)) {
            if let Some(last) = self.pending.pop() {
                *frame = last.frame;
            }
            return;
        }
        // A noon-light level's pass (not a level's entry, `ViewStart`'s): `+0A337`'s sky task comes after the floor's
        // half, which is drawn with the light the pass began with (and on the level's first, the dark colours and the
        // tables before the fog: after the stairs); the walls and flats as the task left it.
        let entered = scene.drawn.iter().any(|d| matches!(d, drawn::Drawn::ViewStart { .. }));
        if pass == "play"
            && !entered
            && let Some((before, fog_put)) = scene.noon_before
        {
            let mut floor = scene.clone();
            floor.walls_lit = Some((scene.sight, scene.view_light.clone()));
            if fog_put {
                floor.fog_tables = scene.floor_fog;
            }
            floor.sight = before;
            (floor.view_light, floor.view_near_lights, floor.view_dark) = (None, None, None);
            floor.noon_before = None;
            self.draw_pass(pass, &floor, frame);
            return;
        }
        self.draw_pass(pass, scene, frame);
    }

    /// The command keys' weapon (`+03B8E`) or a spell's hands, as the pass drew them, into the buffer.
    /// DS:B038 through the pass's records, all of them in order whichever the pass draws: each box's tiles (a text
    /// box's, a choice box's) and each `Drawn::Tiles` make them current; a box in those current (`CURRENT_TILES`)
    /// takes them (none known: a transplant's from a set the port doesn't know, said, marble's taken).
    fn tiles_followed(&mut self, drawn: &[drawn::Drawn]) {
        self.current_tiles.clear();
        for d in drawn {
            match d {
                drawn::Drawn::TextBox { tiles, .. } if *tiles == interface::CURRENT_TILES => {
                    let tiles = self.box_tiles.unwrap_or_else(|| {
                        rrc_runtime::note(
                            "a box in the tiles current, not known at the transplant (DS:B038): marble's taken",
                        );
                        interface::MARBLE
                    });
                    self.current_tiles.push_back(tiles);
                    self.box_tiles = Some(tiles);
                }
                drawn::Drawn::TextBox { tiles, .. } | drawn::Drawn::Tiles(tiles) => self.box_tiles = Some(*tiles),
                drawn::Drawn::Choice(b) => self.box_tiles = Some(b.tiles),
                _ => {}
            }
        }
    }

    fn weapon_drawn(&mut self, scene: &Scene) {
        if let Some((name, frame)) = &scene.hand {
            let picture = self.pictures.entry(name.clone()).or_insert_with(|| {
                texts::game_file(name).unwrap_or_else(|e| panic!("a spell's hands: {e}"))
            });
            interface::spell_hand(&mut self.buffer, picture, *frame);
        }
        if let Some((0xFF, frame)) = scene.weapon
            && scene.prow
        {
            // The page holds the boat's prow: its own place whole (+03966), or at the weapon's frame (+03C11).
            if frame != 0 {
                unported("a boat's prow at a weapon frame past its first (ACD.EXE+03C94)");
                return;
            }
            let img = self
                .pictures
                .entry(PROW.to_string())
                .or_insert_with(|| texts::game_file(PROW).unwrap_or_else(|e| panic!("the boat's prow: {e}")));
            interface::prow(&mut self.buffer, img);
        } else if let Some((kind, frame)) = scene.weapon
            && let Some(name) = interface::weapon_file(kind, frame)
        {
            let cif = self.pictures.entry(name.clone()).or_insert_with(|| {
                texts::game_file(&name).unwrap_or_else(|e| panic!("the weapon's picture: {e}"))
            });
            if kind == 6 {
                interface::bow(&mut self.buffer, cif);
            } else {
                interface::weapon(&mut self.buffer, cif, kind, frame);
            }
        }
    }

    /// world_loop's pass: the view drawn from where the camera was as it began (`moved_position`,
    /// `player_angle`), before the player moves; its rectangle copied to the screen (`+0A7B4`).
    fn draw_pass(&mut self, pass: &str, scene: &Scene, frame: &mut rrc_runtime::present::Frame) {
        // No cinematic plays on: its player let go.
        self.cinematic = None;
        // A message box answered: what its pass drew after it.
        if pass == "message" {
            let kept = std::mem::take(&mut self.after_wait);
            self.records(&kept, frame);
            return;
        }
        if scene.stage == Stage::MainMenu {
            // Out of the world (the player's death): the world's next pass is a first one again.
            self.in_world = false;
            // What the pass drew before it came to the menu (the load screen's last poll).
            let begun = scene.drawn.iter().position(|d| *d == drawn::Drawn::MainMenu);
            self.records(&scene.drawn[..begun.unwrap_or(0)], frame);
            self.main_menu(scene, frame, begun.is_none());
            return;
        }
        // The creation's screens: what their code drew.
        if scene.stage == Stage::Creation {
            self.records(scene.drawn, frame);
            return;
        }
        // Into the world from a screen (a new game's start, a game loaded from the main menu): what the pass drew
        // before world_loop (the palette, the interface), then its first pass from the loop's top, the view drawn
        // from where the level puts the player.
        // (A screen's poll before it, the main menu's load screen, is drawn as a screen below.)
        // A tick that ends in a level entered (a screen's wait whose journey made the place, the world map's staff
        // dungeon's screen clicked): the same.
        // A level's first pass that stops in a screen its hotkeys open (the world map from a building's door): its
        // view is drawn into the buffer, never copied, and the screen's records come after it.
        let view_start = scene.drawn.iter().rposition(|d| matches!(d, drawn::Drawn::ViewStart { .. }));
        let screen_after = view_start.is_some() && stops_in_screen(scene.modal);
        if (scene.modal == Modal::World || screen_after) && view_start.is_some() {
            self.in_world = false;
        }
        if (pass == "play" || scene.modal == Modal::World) && !std::mem::replace(&mut self.in_world, true) {
            self.camera = Some(scene.camera);
            let split = if screen_after { view_start.map_or(0, |at| at + 1) } else { scene.drawn.len() };
            let (level_drawn, screen_drawn) = scene.drawn.split_at(split);
            // A message box its first pass shows and takes off (`+1730C`, from the command keys) is drawn over its
            // view, after it, in its place about the compass.
            let boxed = message_box(level_drawn);
            let in_view = |i: usize, d: &drawn::Drawn| {
                boxed.as_ref().is_some_and(|r| r.contains(&i))
                    || matches!(d, drawn::Drawn::Compass | drawn::Drawn::MapOverlay { .. } | drawn::Drawn::Stops)
            };
            let (view_records, records): (Vec<_>, Vec<_>) =
                level_drawn.iter().enumerate().partition(|&(i, d)| in_view(i, d));
            let records: Vec<drawn::Drawn> = records.into_iter().map(|(_, d)| d.clone()).collect();
            let mut view_records: Vec<drawn::Drawn> = view_records.into_iter().map(|(_, d)| d.clone()).collect();
            view_records.extend(screen_drawn.iter().cloned());
            self.records(&records, frame);
            let start = scene.drawn.iter().rev().find_map(|d| match d {
                drawn::Drawn::ViewStart { sight, flags, .. } => Some((sight, flags)),
                _ => None,
            });
            // The view the pass drew before the level was entered (a door's way out): its floor's liquid animation
            // went on a frame (`+0DEA8`), drawn over since.
            let before = scene.drawn.iter().rev().find_map(|d| match d {
                drawn::Drawn::ViewStart { before, .. } => Some(*before),
                _ => None,
            });
            let program = rrc_runtime::original::program();
            if before.flatten().is_some_and(|liquid| liquid != 0) && (program.bytes(WATER_PAGE, 1)[0] as i8) >= 0 {
                self.water_frame = (self.water_frame + 1) % 5;
            }
            let (started, fogged);
            let mut first = scene.clone();
            // A level entered: its view is from where the level put the player, lit as the view's start recorded it.
            // A game loaded from the main menu: as its first pass began (the load screen runs world_loop).
            if let Some((sight, flags)) = start {
                (first.view_camera, first.view_liquid) = (None, None);
                // `world_flags` as the view saw them (`light_by_hour` sets 8000h by day in the command keys, after
                // it). Fogged by its own first pass's sky task (before the floor's cells and the walls): lit as the
                // fog left it, its dark colours, and its flags (`+23441`: `world_flags` & 7FFFh, `world_flags2` | 20h).
                let mut f = flags.clone();
                f.world = scene.view_world.unwrap_or(f.world);
                let fogged_by_task = scene.view_fog.is_some_and(|(_, task)| task == 1);
                if fogged_by_task {
                    f.world &= 0x7FFF;
                    f.world2 |= 0x20;
                }
                fogged = f;
                first.flags = &fogged;
                if !fogged_by_task {
                    // A noon light's fog is put on after the floor's half (+0A33E): the floor's half as the level's
                    // load left the tables (NORMAL.LGT), the walls and flats as the fog did.
                    if scene.view_noon.is_some() {
                        first.walls_lit = Some((scene.sight, scene.view_light.clone()));
                        first.fog_tables = scene.floor_fog;
                    }
                    // With the near lights its pass lists before the view (+0A303's +0E12E), as the view drew: the
                    // view's start is before them.
                    let mut lit = sight.clone();
                    let (count, near) = scene
                        .view_near_lights
                        .clone()
                        .unwrap_or((scene.sight.near_light_count, scene.sight.near_lights.clone()));
                    (lit.near_light_count, lit.near_lights) = (count, near);
                    started = lit;
                    first.sight = &started;
                    first.view_light = None;
                    first.view_dark = None;
                }
            }
            first.drawn = &view_records;
            self.liquid = first.sight.liquid;
            self.draw_pass("play", &first, frame);
            return;
        }
        // A screen's poll (`wait_for_click`): the pointer drawn at the mouse (+077EC), the buffer the screen drew
        // into copied to the screen (+09466). Closing, the pointer is taken off (+0541E) and the buffer copied
        // (+09466), and the world's pass goes on: what it draws after the hotkeys.
        if pass != "play" {
            let n = frame.pixels.len().min(self.buffer.len());
            // The game menu's poll: its buttons redraw the volumes' boxes and the detail's bar into the buffer
            // (+25C28, +25C68), drawn again from the settings.
            if scene.began == Modal::GameMenu {
                let s = scene.settings;
                let menu = self.menu.get_or_insert_with(interface::Menu::load);
                menu.draw(&mut self.buffer, s.sound_volume, s.music_volume, s.detail);
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
                // The original takes the pointer off the buffer before a button draws (+0541E) and keeps what is
                // under it again after (+05454): the screen just copied has nothing of the last frame's under it.
                self.screen_pointer.copied_over();
                self.screen_pointer.put_on(
                    &mut self.buffer,
                    &mut frame.pixels,
                    scene.menu_pointer.unwrap_or((scene.bar.1, scene.bar.2)),
                    false,
                );
            }
            // The world's pass going on after the poll: its weapon (the command keys' `+03B8E`) and its compass (+04957)
            // drawn into the buffer where they come, whatever screen the pass then stops in (a new level's, from the
            // minute's check after them). A screen the hotkeys opened came after the weapon, which its kept screen has;
            // the world map a quest dungeon's way out opened came before the command keys, which draw it after.
            // The screen the pass goes on from is copied out (+09466) before them: a view then copied shaken (a hit's
            // `view_shift`) leaves its edges as that copy put them.
            let compass_at = scene.drawn.iter().position(|d| matches!(d, drawn::Drawn::Compass));
            let copied_at = if scene.modal == Modal::World { compass_at } else { None };
            let (before, after) = scene.drawn.split_at(copied_at.unwrap_or(scene.drawn.len()));
            self.drawn_after_poll(scene, before, frame);
            if scene.modal == Modal::World {
                // The rest's first pass, from its choice (+15BED's +15D70): its text into the buffer.
                if let Some(text) = &scene.rest {
                    let font = self
                        .fonts
                        .entry(choice::FONT)
                        .or_insert_with(|| interface::Font::named(choice::FONT));
                    font.centred(&mut self.buffer, text, 0xA0, 0x14, 0x3E);
                }
                self.screen_pointer
                    .take_off_from(&mut self.buffer, &mut frame.pixels);
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
                // After the world map a way out opened, `input_frame` went on: its mouse zones' pointer (+28542). After a
                // bar button's screen it doesn't: `click_bar` was the zones' last act (+286C1).
                if scene.after_exit && !scene.after_bar {
                    self.bar_pointer(scene, frame);
                }
                self.drawn_after_poll(scene, after, frame);
                // The world's pass after the command keys (+04C7B): the effect's text into the view.
                self.effect_drawn(scene);
                self.after_hotkeys(scene, frame, !scene.after_pick);
            }
            // The view's place as the pass left it (a save moves it, +0A961): the next pass draws from it.
            self.camera = Some(scene.camera);
            return;
        }
        // Nothing drawn before a pass of the world's has (a level's entry draws first, above). Then the view's place as
        // the pass began (the step's: an edit at the sync point is in it), else as the last left it.
        let Some(kept) = self.camera.replace(scene.camera) else {
            return;
        };
        // A message box the actors' or the missiles' step showed and took off (`+1730C`: an artifact a creature's blow
        // broke, a job's person an arrow captured), before the view: over the buffer and the screen as the last pass
        // left them. Played live, a pass that waits in one hasn't drawn its view.
        let view_next = scene.drawn.iter().position(|d| matches!(d, drawn::Drawn::ViewNext));
        if let Some(at) = view_next {
            let mut from = 0;
            while let Some(r) = message_box(&scene.drawn[from..=at]) {
                self.records(&scene.drawn[from + r.start..from + r.end], frame);
                from += r.end;
            }
            if let Some(stops @ drawn::Drawn::Stops) = scene.drawn.get(at + 1) {
                self.drawn(stops, frame);
                return;
            }
        }
        let camera = scene.view_camera.unwrap_or(kept);
        let liquid = std::mem::replace(&mut self.liquid, scene.sight.liquid);
        // The animation is the one `liquid_seen` picks as the pass begins (+0A483).
        let liquid = scene.view_liquid.unwrap_or(liquid);
        let level = scene.level;
        // The light tables are the file `+23576` read with the fog put on, until a level's load reads NORMAL.LGT.
        self.level_textures(scene);
        if let Some((sight, _)) = scene.walls_lit {
            let dark = sight.dark.first().copied().unwrap_or(0);
            // The walls after the reads before them (the floor's half may be drawn with the tables before those).
            let fog = scene.walls_fog;
            let mut key = level.inf_key().to_vec();
            key.extend([u8::from(fog), dark]);
            if self.walls_textures.as_ref().is_none_or(|(k, _)| *k != key) {
                let inf = texts::level_inf(level.inf_key());
                self.walls_textures = Some((key, textures::pages(&inf, dark, fog)));
            }
        }
        // The light tables' block's tables past the LGT's: a blended creature's placing fills the 15th and 16th
        // (`+25DCE`, this pass's records); the 16th keeps it, or what the memory held (given).
        for d in scene.drawn {
            if let &drawn::Drawn::BlendColours(a, b) = d {
                self.light_block_blend = Some((level.inf_key().to_vec(), vec![a; 256]));
                self.light_block_last = Some(vec![b; 256]);
            }
            if let &drawn::Drawn::DarkTable { filled } = d {
                self.light_dark_filled = filled;
                self.light_block_blend = None;
            }
        }
        if let Some((key, _)) = &mut self.light_block_blend
            && key.is_empty()
        {
            *key = level.inf_key().to_vec();
        }
        let blend = self
            .light_block_blend
            .as_ref()
            .filter(|(k, _)| k == level.inf_key())
            .map(|(_, table)| table.as_slice());
        for (_, t) in self.textures.iter_mut().chain(self.walls_textures.iter_mut()) {
            textures::tables_past(
                &mut t.sprite_lights,
                self.light_dark_filled,
                blend,
                self.light_block_last.as_deref(),
            );
        }
        let walls_textures = scene.walls_lit.as_ref().and(self.walls_textures.as_ref()).map(|(_, t)| t);
        let Some((_, textures)) = &self.textures else {
            return;
        };
        let pages = &textures.pages;
        let rect = |i: usize| level.view_rect.get(i).copied().unwrap_or(0);
        let program = rrc_runtime::original::program();
        let (clip, projection) = (view_clip(level), projection(level));
        // Lit as the view was drawn, before command_keys set the light for the pass after (+048FB, +04B84).
        let mut lit = scene.sight.clone();
        if let Some((radius, levels)) = &scene.view_light {
            (lit.light_radius, lit.light_levels) = (*radius, levels.clone());
        }
        if let Some((count, near)) = &scene.view_near_lights {
            (lit.near_light_count, lit.near_lights) = (*count, near.clone());
        }
        // Unlit (`world_flags` & 8000h) as the view saw them: by day `light_by_hour` sets it after the view.
        let mut view_flags = scene.flags.clone();
        view_flags.world = scene.view_world.unwrap_or(view_flags.world);
        let mut eye = eye(level, &lit, &view_flags, scene.moving_lights, camera);
        eye.finer = scene.finer;
        let unlit = eye.unlit;
        let levels = |i: usize| lit.light_levels.get(i).copied().unwrap_or(0);
        let cells = view_cells(&scene.map, &scene.map2, &scene.floor, level, scene.sight, scene.flags);
        if self.buffer.len() < view::WIDTH * 200 {
            self.buffer.resize(view::WIDTH * 200, 0);
        }
        // The floor's half, then the ceiling's (unless `world_flags` & 44h or DS:CB5C), as world_loop runs
        // them (+0A325, +0A356).
        let dark = scene.view_dark.unwrap_or(&scene.sight.dark).first().copied().unwrap_or(0);
        let world = scene.view_world.unwrap_or(scene.flags.world);
        let recoloured: Vec<u8>;
        let background = if liquid == 0 {
            planes::Background::Dark
        } else if (program.bytes(WATER_PAGE, 1)[0] as i8) < 0 {
            planes::Background::Nothing
        } else {
            // +0DEA8: the next of the animation's 5 frames, as the pages hold it: the file `+0DFDB` read last, the
            // water's recoloured by `+002F2` at a light step.
            self.water_frame = (self.water_frame + 1) % 5;
            let water_frame = scene.given.and_then(|g| g.liquid).filter(|&f| f < 5).unwrap_or(self.water_frame);
            let given = self.liquid_given.as_ref().map(|(_, pages)| {
                let k = usize::from(water_frame);
                let at = (k / 2) * 0x10000 + (k & 1) * 0x7D00;
                pages.get(at..at + textures::FRAME).unwrap_or(&[])
            });
            let water = match scene.liquid_pages.read {
                WATER_FILE => true,
                LAVA_FILE => false,
                _ => liquid == 1 || world & 4 != 0,
            };
            let animation = self.animations[usize::from(!water)]
                .get_or_insert_with(|| textures::animation(water));
            let at = usize::from(water_frame) * textures::FRAME;
            let frame = animation.get(at..).unwrap_or(&[]);
            match scene.liquid_pages.step {
                _ if given.is_some() => planes::Background::Picture(given.unwrap_or(&[])),
                Some(step) => {
                    let lights = &textures.sprite_lights;
                    recoloured = frame
                        .iter()
                        .take(textures::FRAME)
                        .map(|&b| lights.get(usize::from(step) + usize::from(b)).copied().unwrap_or(b))
                        .collect();
                    planes::Background::Picture(&recoloured)
                }
                None => planes::Background::Picture(frame),
            }
        };
        // +22C81 (light_by_hour's, outdoors): the sky's dither by the time, before noon dither.img, else dither2.img,
        // read into DS:CD04's segment as DS:3C89 changes; the segment keeps it (by the time when none was read since a
        // transplant).
        match scene.sky_dither {
            outdoors::DITHER => self.dither_held = Some(0),
            outdoors::DITHER2 => self.dither_held = Some(1),
            _ => {}
        }
        let sky = if world & 4 != 0 {
            let later = self.dither_held.unwrap_or(usize::from(scene.time_of_day >= 0x200));
            let name = if later == 1 { "DITHER2.IMG" } else { "DITHER.IMG" };
            Some(
                self.dithers[later]
                    .get_or_insert_with(|| texts::game_file(name).unwrap_or_else(|e| panic!("the sky's dither: {e}")))
                    .clone(),
            )
        } else {
            None
        };
        // The horizon's pictures, the clouds' first (`+2339D`): read whole, made again and recoloured at a light step
        // through DS:CCC2's tables (`+0027A`'s `+22C6E`). Those the simulation couldn't make again at a transplant, as
        // the original held them there; once it makes its own, its own.
        if !scene.horizon.missing {
            self.horizon_given = None;
        }
        let given = scene.horizon.missing.then(|| match &self.horizon_given {
            Some(given) => given.pictures(scene.horizon.cloud_count, scene.horizon.terrain_count),
            None => {
                unported(
                    "the horizon's pictures at a transplant, made for another place or time, not given (ACD.EXE+231F9)",
                );
                Vec::new()
            }
        });
        let horizon: Vec<planes::OnHorizon> = given.unwrap_or_else(|| {
            scene
                .horizon
                .clouds
                .iter()
                .chain(&scene.horizon.terrain)
                .filter_map(|p| {
                    let img = self.pictures.entry(p.file.clone()).or_insert_with(|| {
                        texts::game_file(&p.file).unwrap_or_else(|e| panic!("a horizon's picture: {e}"))
                    });
                    let word = |at: usize| -> Option<usize> {
                        Some(usize::from(u16::from_le_bytes([*img.get(at)?, *img.get(at + 1)?])))
                    };
                    let (width, height) = (word(4)?, word(6)?);
                    let mut pixels = img.get(12..12 + width * height)?.to_vec();
                    if let Some(step) = scene.horizon.step {
                        for b in &mut pixels {
                            *b = textures.sprite_lights.get(usize::from(step) + usize::from(*b)).copied().unwrap_or(*b);
                        }
                    }
                    Some(planes::OnHorizon { pixels, size: (width as u16, height as u16), x: p.x, z: p.z, row: p.row })
                })
                .collect()
        });
        // +294B1's volcano (`horizon_volcano`): a DFA's frame, `world_frame_count` as the view drew modulo its frames
        // (`+05652`), or the IMG's pixels; neither recoloured at a light step (`+0027A` recolours the terrain and the
        // clouds alone).
        let volcano = match scene.horizon.volcano {
            0 => None,
            kind => {
                let name = texts::nth_text(0x3BA00 + 0x7BD3, usize::from(kind) - 1);
                let file = self.pictures.entry(name.clone()).or_insert_with(|| {
                    texts::game_file(&name).unwrap_or_else(|e| panic!("the volcano's picture: {e}"))
                });
                let word =
                    |at: usize| -> Option<u16> { Some(u16::from_le_bytes([*file.get(at)?, *file.get(at + 1)?])) };
                let (x, z) = (scene.horizon.volcano_x, scene.horizon.volcano_z);
                if kind == 3 {
                    let size = (word(4).unwrap_or(0), word(6).unwrap_or(0));
                    file.get(12..12 + usize::from(size.0) * usize::from(size.1)).map(|p| planes::Volcano {
                        pixels: p.to_vec(),
                        size,
                        x,
                        z,
                        img: true,
                    })
                } else {
                    let size = (word(6).unwrap_or(0), word(8).unwrap_or(0));
                    let frames = scene.given.and_then(|g| g.volcano).unwrap_or(scene.view_frames);
                    match frames.checked_rem(word(0).unwrap_or(0)) {
                        Some(frame) => view::dfa_frame(file, frame).map(|pixels| planes::Volcano {
                            pixels,
                            size,
                            x,
                            z,
                            img: false,
                        }),
                        None => {
                            unported("the volcano's DFA with no frames (ACD.EXE+29503: a division by 0)");
                            None
                        }
                    }
                }
            }
        };
        // +0DD85: the lights at DS:C3DE, then the moving ones (DS:BBCC).
        let lights_at: Vec<_> = eye
            .lights
            .near
            .iter()
            .chain(&eye.lights.more)
            .copied()
            .collect();
        // +0E41A's objects outdoors, unless fogged: read once, the moons' frames for the day.
        let outdoors_sky = world & 4 != 0 && !scene.view_fog.is_some_and(|(fogged, _)| fogged);
        if outdoors_sky {
            let day = scene.sky_state.2;
            self.sky.get_or_insert_with(sky::Sky::load).frames_for(day);
        }
        // DS:43C0's block: the file DS:3C85 names, read into it as it changed; before one is, the block as it is.
        let sky_table = match scene.sky_file {
            (0 | 0xFFFF, at) => self.sky_block.clone().map(|block| (block, usize::from(at))),
            (file, at) => {
                let name = texts::name(rrc_runtime::original::program().bytes(0x3BA00 + u32::from(file), 13));
                Some((interface::sky_table(&name), usize::from(at)))
            }
        };
        let sky_objects = match (&self.sky, &sky_table) {
            (Some(s), Some((table, at))) if outdoors_sky => Some((
                s,
                sky::Now {
                    weather: scene.sky_state.0,
                    time_of_day: scene.time_of_day,
                    latitude: scene.sky_state.1,
                    day: scene.sky_state.2,
                    angle: camera.angle,
                    finer: scene.finer.map(|finer| finer.angle),
                },
                table.as_slice(),
                *at,
            )),
            _ => None,
        };
        let mut planes = planes::Planes {
            eye: planes::Eye { x: camera.x, z: camera.z, y: camera.y, angle: camera.angle },
            finer: scene.finer,
            built: {
                let (z, angle, _) = scene.tables.unwrap_or((camera.z, camera.angle, level.wall_height));
                planes::Eye { x: camera.x, z, y: camera.y, angle }
            },
            sines: movement::sines(),
            projection,
            clip,
            wall_height: scene.tables.map_or(level.wall_height, |(_, _, walls)| walls) as i16,
            built_rows: scene.tables_rows,
            flags: world,
            flags2: scene.flags.world2,
            fog: scene.view_fog.unwrap_or({
                let fogged = scene.flags.world2 & 0x20 != 0;
                (fogged, u8::from(fogged))
            }),
            horizon: &horizon,
            volcano,
            dark,
            ceiling_fill: scene.view_dark.unwrap_or(&scene.sight.dark).get(1).copied().unwrap_or(0),
            lights: &lights_at,
            most: levels(0),
            floor: &scene.floor,
            floor_limit: level.floor_limit,
            page: pages.first().map_or(&[][..], Vec::as_slice),
            ceiling: level.ceiling_texture.wrapping_sub(inf::PAGE_FRAME) << 4,
            sky: sky.as_deref(),
            sky_objects,
            tables: &self.plane_tables,
        };
        // Not built since a transplant: what the given tables were built at, else the camera's. An eye put
        // elsewhere without a build (DS:127C clear) draws from the tables as they were.
        if scene.tables.is_none() {
            let held = *self
                .held_build
                .get_or_insert_with(|| planes.held_build(level.wall_height));
            if let Some((z, angle, walls)) = held {
                (planes.built.z, planes.built.angle, planes.wall_height) = (z, angle, walls as i16);
            }
        }
        let painter = view::Painter {
            buffer: &mut self.buffer,
            pages,
            clip,
            projection,
            dark: scene.view_dark.unwrap_or(&scene.sight.dark).first().copied().unwrap_or(0),
            dither: DITHER,
            unlit,
            near_depth: &mut self.near_depth,
            paint: true,
            last_steps: 0,
            first_page: first_page(),
            mapped: None,
        };
        let names: Vec<Option<String>> = scene
            .shown
            .iter()
            .map(|s| listed_picture(s, level, scene.shown_people, scene.people))
            .collect();
        for name in names.iter().flatten() {
            if !self.pictures.contains_key(name) {
                let bytes =
                    texts::game_file(name).unwrap_or_else(|e| panic!("a creature's picture: {e}"));
                self.pictures.insert(name.clone(), bytes);
            }
        }
        let mut listed: Vec<view::Listed> = scene
            .shown
            .iter()
            .zip(&names)
            .map(|(s, name)| {
                let r = &s.record;
                listed(
                    s,
                    match name {
                        Some(n) => self.pictures.get(n).map(Vec::as_slice),
                        // A level's flat: its picture as the INF's @FLATS read it.
                        None if r.state & 0xC0 != 0xC0 && u16::from(r.state) >= level.flat_base => {
                            textures
                                .flats
                                .get(usize::from(u16::from(r.state) - level.flat_base))
                                .and_then(|f| f.bytes.as_deref())
                        }
                        None => None,
                    },
                )
            })
            .collect();
        link_same(&scene.shown, &mut listed);
        for (l, to) in listed.iter_mut().zip(scene.on_their_way.map_or(&[][..], |(to, _)| to)) {
            if let Some(to) = to {
                l.on_its_way(*to);
            }
        }
        let mut walk = view::Walk::new(cells, eye, painter);
        walk.door_part = scene.on_their_way.map(|(_, part)| part);
        walk.fading = scene.moving_walls.to_vec();
        walk.begin(scene.side_start);
        walk.sprites = Some(view::Sprites {
            records: &level.flats,
            base: level.flat_base,
            pictures: &textures.flats,
            lights: &textures.sprite_lights,
            listed: &listed,
            frames: scene.view_frames as u8,
            counts: &level.flat_frames.0,
            given: scene.given.map_or(&[], |g| &g.flats),
            memory: None,
            province: scene.province,
        });
        // The builds since the last view, as they wrote the tables' memory, and the blocks allocated among them on what
        // the heap held (`+0A561`).
        for (i, &build) in scene.table_builds.iter().enumerate() {
            if let Some((_, floor, ceiling)) = scene.table_allocated.filter(|a| a.0 == i) {
                *planes.tables.borrow_mut() = planes::Tables::from_bytes(floor, ceiling);
            }
            planes.apply(build);
        }
        if let Some((_, floor, ceiling)) = scene.table_allocated.filter(|a| a.0 >= scene.table_builds.len()) {
            *planes.tables.borrow_mut() = planes::Tables::from_bytes(floor, ceiling);
        }
        if planes.floor_half(walk.painter.buffer, background) {
            walk.floor();
            planes.floor_rows(walk.painter.buffer);
        }
        let noon = scene.view_noon.or((level.noon_light != 0).then_some(planes.ceiling_fill));
        if let Some(colour) = noon {
            // +0A33E: with a noon light (DS:CB5C, the INF's *CEILING), DS:CD1A's task again in place of the ceiling's
            // half, indoors too: always fogged (`+23441`), the rows above the horizon filled (`+2347C`) with the colour
            // its fog left (on the level's first pass `+2352F` sets it after the floor's half was drawn).
            planes.fogged_rows(walk.painter.buffer, colour);
        } else if world & 0x44 == 0 {
            planes.ceiling_half(walk.painter.buffer);
        }
        // A noon-light level's first pass: its walls and flats as `+0A33E`'s fog left the tables and the light
        // (`world_flags` & 7FFFh, `+2349E`).
        if let (Some((sight, light)), Some(t)) = (&scene.walls_lit, walls_textures) {
            let mut lit = (*sight).clone();
            if let Some((radius, levels)) = light {
                (lit.light_radius, lit.light_levels) = (*radius, levels.clone());
            }
            let mut flags = scene.flags.clone();
            flags.world &= 0x7FFF;
            let after = crate::eye(level, &lit, &flags, scene.moving_lights, camera);
            (walk.eye.lights, walk.eye.unlit, walk.painter.unlit) = (after.lights, after.unlit, after.unlit);
            walk.painter.pages = &t.pages;
            walk.painter.dark = sight.dark.first().copied().unwrap_or(0);
            if let Some(sprites) = walk.sprites.as_mut() {
                (sprites.pictures, sprites.lights) = (&t.flats, &t.sprite_lights);
            }
        }
        walk.walls();
        // The last sprite drawn leaves its height in DS:A84C (+0C628).
        if let Some(height) = walk.sprite_height {
            self.text_blink = height;
        }
        // move_player's input_frame: the gauges, on the screen and in the buffer.
        // world_loop's +0DF13 leaves DS:9288 70h, then each gauge drawn its colour.
        self.text_colour = Some(interface::gauges(&mut self.buffer, &mut frame.pixels, &scene.gauges).unwrap_or(0x70));
        self.bar_pointer(scene, frame);
        // Its end (+28E12): a place spell's clicks left.
        if let Some(text) = interface::place_clicks(scene.place_clicks) {
            let menu = self.menu.get_or_insert_with(interface::Menu::load);
            menu.font().draw(&mut self.buffer, &text, 0xBE, 2, 0x70);
            menu.font().draw(&mut self.buffer, &text, 0xBD, 2, 0x9F);
        }
        // A bar button's status, the last thing input_frame does: under what the pass draws after it, the weapon too.
        self.status_drawn(scene, true, frame);
        // world_loop's +0A3A2: the snow's flakes into the buffer in colour 10h (+0E26B).
        for &(x, y, block) in scene.flakes {
            let at = usize::from(y) * view::WIDTH + usize::from(x);
            let spots: &[usize] = if block { &[0, 1, view::WIDTH, view::WIDTH + 1] } else { &[0] };
            for &d in spots {
                if let Some(p) = self.buffer.get_mut(at + d) {
                    *p = 0x10;
                }
            }
        }
        // Or the rain's drops (+0E1A2): a streak of 8 pixels in colour 67h down to the left from each place, by 16-bit
        // offsets (a drop past the left edge wraps to the right end of the row above: rain_drop_past_left_kept).
        for &(x, y) in scene.raindrops {
            let at = y.wrapping_mul(view::WIDTH as u16).wrapping_add(x);
            for (row, back) in [(0u16, 0u16), (1, 0), (2, 1), (3, 1), (4, 1), (5, 2), (6, 2), (7, 2)] {
                let i = at.wrapping_add(row * view::WIDTH as u16 - back);
                if let Some(p) = self.buffer.get_mut(usize::from(i)) {
                    *p = 0x67;
                }
            }
        }
        // command_keys: the rest's text (+15F75's +15F99: in DS:1026's font, centred on x A0h at row 14h in 3Eh); a
        // building's greeting (+04903: a message box shown and taken off, before the compass's place); the weapon
        // (+038CE's +03B8E, or a spell's hands, +2A718), then the keys carried (+04D2F), the cell's message (+00550).
        if let Some(text) = &scene.rest {
            let font = self
                .fonts
                .entry(choice::FONT)
                .or_insert_with(|| interface::Font::named(choice::FONT));
            font.centred(&mut self.buffer, text, 0xA0, 0x14, 0x3E);
        }
        // Played live, the vision begun there: its pass has drawn into the buffer alone, which the vision keeps; the
        // screen stays the last pass's, which it fades.
        if scene.for_vision
            && let Some(kept) = scene.drawn.iter().rposition(|d| matches!(d, drawn::Drawn::KeepScreen))
        {
            self.records(&scene.drawn[..=kept], frame);
            return;
        }
        // The vision (`+1ECEF`) after the rest's text: the screen kept as its last cinematic began, read back and
        // copied as the level is had back (`+0A6B5`), and the place's palette; its cinematics' pictures are `shows`'.
        // The sky's colours after it (`+15F50`'s `+22C81`) come before the rest's box (drawn again at the pass's end:
        // the same colours).
        if std::mem::take(&mut self.shown_in_pass) {
            let at = scene.drawn.iter().position(|d| matches!(d, drawn::Drawn::Compass));
            for d in &scene.drawn[..at.unwrap_or(scene.drawn.len())] {
                if matches!(
                    d,
                    drawn::Drawn::Cleared
                        | drawn::Drawn::KeepScreen
                        | drawn::Drawn::ScreenBack
                        | drawn::Drawn::Copied
                        | drawn::Drawn::Black
                        | drawn::Drawn::Palette(_)
                        | drawn::Drawn::SkyColours { .. }
                ) {
                    self.drawn(d, frame);
                }
            }
        }
        // A message box before the compass: one the weapon's blow showed (after `Drawn::Weapon`) or a hotkey (after
        // `Drawn::Hotkeys`) over the weapon's picture, below; any other before it (a building's greeting).
        let compass_at = scene.drawn.iter().position(|d| matches!(d, drawn::Drawn::Compass));
        let weapon_at = scene.drawn[..compass_at.unwrap_or(0)]
            .iter()
            .position(|d| matches!(d, drawn::Drawn::Weapon | drawn::Drawn::Hotkeys));
        let from = view_next.map_or(0, |at| at + 1);
        if let Some(at) = compass_at
            && from <= weapon_at.unwrap_or(at)
            && let Some(r) = message_box(&scene.drawn[from..weapon_at.unwrap_or(at)])
        {
            self.records(&scene.drawn[from + r.start..from + r.end], frame);
        }
        // +05104, after the greeting and before the weapon: the fog layer over the view, through the light block, the
        // view's height (DS:C3A2) its rows'.
        if let Some(layer) = &scene.fog_layer {
            let height = rect(3);
            let texture = self.fog_texture.get_or_insert_with(fog::texture);
            let mut grid = fog::grid(texture, layer, height);
            let lights = self.textures.as_ref().map(|(_, t)| t.sprite_lights.clone()).unwrap_or_default();
            fog::light(&mut self.buffer, &mut grid, &lights, layer.far.as_deref(), height);
        }
        self.weapon_drawn(scene);
        if let (Some(w), Some(at)) = (weapon_at, compass_at)
            && let Some(r) = message_box(&scene.drawn[w..at])
        {
            self.records(&scene.drawn[w + r.start..w + r.end], frame);
        }
        // A building entered within the blow (a wall bashed open, `+03DCB`, after `Drawn::Weapon`): `+04118`'s fade
        // (`+16EF2`) of the screen the last pass left, the buffer and the screen cleared after the weapon's picture; the
        // interior is the next pass's. (A screen's own darkening in the pass, the sheet's or the logbook's, is its.)
        let blow = scene.drawn.iter().position(|d| matches!(d, drawn::Drawn::Weapon));
        if blow
            .and_then(|w| scene.drawn.get(w..compass_at.unwrap_or(scene.drawn.len())))
            .is_some_and(|after| after.contains(&drawn::Drawn::Darkened))
        {
            self.drawn(&drawn::Drawn::Darkened, frame);
        }
        self.over_view(scene);
        self.status_drawn(scene, false, frame);
        // Then the hotkeys' game menu, drawn into the buffer: the pass waits in it for a click, whose polls
        // copy it to the screen.
        if scene.menu_shown {
            let s = scene.settings;
            let menu = self.menu.get_or_insert_with(interface::Menu::load);
            menu.draw(&mut self.buffer, s.sound_volume, s.music_volume, s.detail);
            return;
        }
        // A screen the hotkeys opened that draws what its code drew (the spell list), or the world map (the key's, or a
        // quest dungeon's way out's in move_player, `+04563`, after the view was drawn into the buffer): the pass stops
        // there, before the compass, the pointer and the view's copy. A pass played live that stopped elsewhere (the
        // status's box, a level's load) the same: what it had drawn, to where it stopped.
        let compass_at = scene.drawn.iter().position(|d| matches!(d, drawn::Drawn::Compass));
        let halted = self.stopped.is_none() && matches!(scene.drawn.last(), Some(drawn::Drawn::Stops));
        if halted || stops_in_screen(scene.modal) {
            // A screen opened after the compass (the minute's level check, +04BB9): the compass first, what the
            // screen drew after it (a greeting's box before it was drawn above).
            match compass_at {
                Some(at) => {
                    let (before, after) = scene.drawn.split_at(at);
                    match message_box(before) {
                        Some(r) => {
                            self.records(&before[..r.start], frame);
                            self.records(&before[r.end..], frame);
                        }
                        None => self.records(before, frame),
                    }
                    let compass = self.compass.get_or_insert_with(interface::Compass::load);
                    compass.draw(&mut self.buffer, scene.angle, scene.state, level.peaceful);
                    self.records(after, frame);
                }
                None => self.records(scene.drawn, frame),
            }
            if halted && scene.modal == Modal::World && click_waited_bare(scene.drawn) {
                self.after_hotkeys(scene, frame, compass_at.is_none());
                self.stopped = Some((frame.clone(), self.pending.len()));
            }
            return;
        }
        let after = &scene.drawn[compass_at.unwrap_or(0)..];
        // The compass (+04D7C at +04957), after the hotkeys (a screen they open comes first) and before the interface's
        // redraw (+04C83), which copies it to the screen with the rest.
        let compass = self.compass.get_or_insert_with(interface::Compass::load);
        compass.draw(&mut self.buffer, scene.angle, scene.state, level.peaceful);
        // A citizen's talk (`npc_click`, from a click the command keys take after the compass), or a palace's ruler's
        // question (`+1B618`): its box drawn into the buffer, and the pass stops before the pointer and the view's
        // copy, so the screen keeps the pass before's picture until the box's poll copies the buffer.
        if matches!(scene.modal, Modal::Talk | Modal::Ruler) {
            self.records(scene.drawn, frame);
            return;
        }
        // A box the pass's command keys left over the view, answered in the pass (the arrival's text, +04ACD: drawn
        // into the buffer and copied, then a key or a button; nothing takes it off). A message box (`+1730C`) taken off
        // in the pass: drawn, dissolved in and copied, taken off, dissolved out and copied.
        if let Some(r) = message_box(after) {
            // The view cleared just before it (a collapse's, `+29024`'s `+04EFD`, the minute's after the compass): the
            // box over the cleared view, which the pass's copy shows.
            let cleared = r.start.checked_sub(1).filter(|&i| matches!(after[i], drawn::Drawn::Clear(..)));
            self.records(&after[cleared.unwrap_or(r.start)..r.end], frame);
            // The main quest's favour asked at a keeper clicked (`+1F692`, after the compass): its pages' message
            // boxes, then its choice drawn into the buffer, where the pass stops before the interface, the pointer and
            // the view's copy; the screen keeps the last box's copy until the choice's poll.
            if scene.modal == Modal::Quest {
                self.records(&after[r.end..], frame);
                return;
            }
        } else if !scene.drawn.iter().any(|d| matches!(d, drawn::Drawn::TextBoxEnd)) {
            let mut boxed = false;
            for d in scene.drawn {
                match d {
                    drawn::Drawn::TextBox { .. } => {
                        self.drawn(d, frame);
                        boxed = true;
                    }
                    drawn::Drawn::Copied | drawn::Drawn::Held if boxed => self.drawn(d, frame),
                    _ => boxed = false,
                }
            }
        }
        // A cinematic the command keys played after the compass (Jagar Tharn's taunt before an encounter, `+1F25C`):
        // the buffer it kept read back and copied to the screen (`+0A7A0`, `+0946A`), over what the pass drew on the
        // screen alone (the mouse zones' pointer on the bar, `+077F0`). The buffer holds what the kept one did: the
        // pass's view, its weapon and the compass.
        if scene.cinematic.is_some()
            && let Some(at) = compass_at
            && let Some(back) = scene.drawn[at..].iter().position(|d| matches!(d, drawn::Drawn::ScreenBack))
            && scene.drawn[at + back..].iter().any(|d| matches!(d, drawn::Drawn::Copied))
        {
            let n = frame.pixels.len().min(self.buffer.len());
            frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
        }
        // +04B66: B, Q and X's map over the buffer, after the compass and the arrival's box.
        for d in scene.drawn.iter().filter(|d| matches!(d, drawn::Drawn::MapOverlay { .. })) {
            self.drawn(d, frame);
        }
        // The view cleared by a click the command keys took after the compass (a den in the wilderness, `+1F74C`'s
        // `+04EFD`) in a pass that draws nothing else of its own (no box, wait, kept screen or copy): the pass's copy
        // shows it.
        let ordinary = |d: &drawn::Drawn| {
            matches!(
                d,
                drawn::Drawn::Compass
                    | drawn::Drawn::Clear(..)
                    | drawn::Drawn::Interface { .. }
                    | drawn::Drawn::SkyColours { .. }
                    | drawn::Drawn::Colour { .. }
                    | drawn::Drawn::MapOverlay { .. }
                    | drawn::Drawn::BarPointer(..)
            )
        };
        if after.iter().all(ordinary) {
            for d in after.iter().filter(|d| matches!(d, drawn::Drawn::Clear(..))) {
                self.drawn(d, frame);
            }
        }
        self.effect_drawn(scene);
        // +04C83: the interface drawn again in the pass's command keys, to the buffer and the screen (a screen closed
        // over it, a spell's effect: `interface_state` & 80h); before it the sky's colours (`+22C81`, `+22D68`).
        let mine = |d: &&drawn::Drawn| {
            matches!(
                d,
                drawn::Drawn::Interface { .. } | drawn::Drawn::SkyColours { .. } | drawn::Drawn::Colour { .. }
            )
        };
        for d in scene.drawn.iter().filter(mine) {
            self.records(std::slice::from_ref(d), frame);
        }
        self.after_hotkeys(scene, frame, false);
    }
}

/// `+2F82C`: a chunk's EMS page (contexts 0 to 3, the chunk's index & 3: each its file read at the page's start,
/// `+2F98F`), 0FFDCh bytes, copied over the draw buffer's segment ([EB8B]:0, the view's buffer at 4E30h in it): the
/// buffer's pixels are the file's from 4E30h. Past the file's end the page holds what was there before: a longer chunk
/// read into it earlier (by this narration, or one before it in the level), else what `ems_windows` kept (the level's
/// texture page, which its load wrote, or the page as an earlier level left it).
fn narration_copied(
    buffer: &mut [u8],
    read: &(Vec<u8>, [Vec<String>; 4]),
    windows: &[Option<Vec<u8>>; 4],
    chunk: &str,
) {
    let Some((_, index)) = narration::chunk_index(chunk) else { return };
    let page = index & 3;
    let n = buffer.len().min(EMS_WINDOW.len());
    let mut known = 0;
    if let Some(window) = &windows[page] {
        buffer[..n].copy_from_slice(&window[..n]);
        known = n;
    }
    let read = read.1[page].iter().cloned();
    for name in read.chain(narration::read_before(chunk)).chain([chunk.to_owned()]) {
        known = known.max(window_read(&mut buffer[..n], &name));
    }
    if known < n {
        unported("a narration's EMS page past its chunks, not a texture page of the level's, copied into the draw buffer (ACD.EXE+2F858)");
    }
}

/// The part of an EMS context a narration's chunk copies into the draw buffer (`+2F82C`: 0FFDCh bytes, the buffer
/// from 4E30h).
const EMS_WINDOW: std::ops::Range<usize> = 0x4E30..0xFFDC;

/// The chunk file `name` read at a page's start, its part in `window`: how many of its bytes it wrote.
fn window_read(window: &mut [u8], name: &str) -> usize {
    let Ok(file) = rrc_runtime::original::file(name) else { return 0 };
    // A chunk shorter than the window's start (1402_01a.VOC, 20001 bytes) writes none of it.
    if file.len() <= EMS_WINDOW.start {
        return 0;
    }
    let m = (file.len() - EMS_WINDOW.start).min(window.len());
    window[..m].copy_from_slice(&file[EMS_WINDOW.start..EMS_WINDOW.start + m]);
    m
}

/// The level's textures' key: its INF, the fog's tables and the light (`Screen::textures`).
fn textures_key(scene: &Scene) -> Vec<u8> {
    let view_dark = scene.view_dark.unwrap_or(&scene.sight.dark);
    let dark = view_dark.first().copied().unwrap_or(0);
    let mut key = scene.level.inf_key().to_vec();
    key.extend([u8::from(scene.fog_tables), dark]);
    key
}

/// `+05A6A`: an FLC's frame (`width` x `height`) copied over the buffer in `clip` (x0, y0, x1, y1, inclusive),
/// colour 0 left out.
fn flc_over(buffer: &mut [u8], p: &flc_player::Player, [x0, y0, x1, y1]: [u16; 4]) {
    let clip = view::Clip { left: x0 as i16, top: y0 as i16, right: x1 as i16, bottom: y1 as i16 };
    interface::raw_clipped(buffer, &p.pixels, p.place, (p.flc.width as u16, p.flc.height as u16), &clip);
}

/// A cinematic's frames (`+0654A`): each the FLC's frames decoded into the player's buffer, the palette set at a
/// round's first, the shown frame copied over the draw buffer (unless it had no chunks), colour 0 left out, in the
/// clip's rows 0 to A7h
/// (`+0618F` with AX 2 and `pointer_drawn` 400h, which `+23040` sets: `+05A6A`), the callback's drawing on it (the
/// text in DS:102C's font, DS:9288's colour as it began, centred on 160 from y AAh, 10 apart; or its area cleared,
/// rows A7h to C6h), shown for its time (the FLC's speed). With the narration there the draw buffer is the screen
/// itself while the cinematic plays (`+2F75A`: DS:A8FE A000:0000, the buffer's memory the samples'); without, the
/// buffer, which `+0946A` copies out. Either was cleared just before (`+1ED9D`'s `+16EF2`): the frames go over black.
impl Screen {
    /// The level's textures (`textures::pages`), built again for another level, fog or light; written into the EMS
    /// contexts they take (`+0F0BC` at a level's load: DS:C8F0 the first), after the narrations read in the level before.
    fn level_textures(&mut self, scene: &Scene) {
        let key = textures_key(scene);
        if self.textures.as_ref().is_none_or(|(k, _)| *k != key) {
            let dark = key[key.len() - 1];
            let inf = texts::level_inf(scene.level.inf_key());
            self.textures = Some((key.clone(), textures::pages(&inf, dark, scene.fog_tables)));
        }
        if self.ems_textures.as_ref() == Some(&key) {
            return;
        }
        let level = &key[..key.len() - 2];
        if self.ems_textures.as_ref().is_none_or(|k| k.get(..k.len().saturating_sub(2)) != Some(level)) {
            self.narration_committed();
            self.narration_read.0 = level.to_vec();
        }
        self.ems_textures = Some(key);
        let Some((_, textures)) = &self.textures else { return };
        let first = usize::from(first_page());
        for (p, page) in textures.pages.iter().enumerate() {
            if let Some(window) = self.ems_windows.get_mut(first + p) {
                *window = page.get(EMS_WINDOW).map(<[u8]>::to_vec);
            }
        }
    }

    /// The narrations read in the level so far, written into `ems_windows` (a page none knows stays unknown unless a
    /// chunk filled its part), and forgotten.
    fn narration_committed(&mut self) {
        let mut read = std::mem::take(&mut self.narration_read.1);
        if let Some(last) = self.narration_last.take() {
            for (page, name) in last.read() {
                read[page].push(name);
            }
        }
        for (window, names) in self.ems_windows.iter_mut().zip(read) {
            for name in names {
                let mut part = window.clone().unwrap_or_else(|| vec![0; EMS_WINDOW.len()]);
                let m = window_read(&mut part, &name);
                if window.is_some() || m == part.len() {
                    *window = Some(part);
                }
            }
        }
    }

    /// A narration shown in the level whose INF is `level`: the one shown before it, if another, counted as read into
    /// its EMS pages; all forgotten in another level, whose load wrote its texture pages there.
    fn narration_seen(&mut self, level: &[u8], n: &narration::Narration) {
        if self.narration_read.0 != level {
            self.narration_committed();
            self.narration_read.0 = level.to_vec();
        }
        if let Some(last) = self.narration_last.take_if(|last| last.key() != n.key()) {
            for (page, name) in last.read() {
                self.narration_read.1[page].push(name);
            }
        }
        self.narration_last = Some(n.clone());
    }

    fn cinematic_shown(&mut self, c: &cinematic::Cinematic, scene: &Scene, screen: &mut rrc_runtime::present::Frame) {
        if let Some(n) = &c.narration {
            // The level's load wrote its texture pages before (a cinematic played before its view is drawn).
            self.level_textures(scene);
            self.narration_seen(scene.level.inf_key(), n);
        }
        if self.cinematic.is_none() {
            let Some(player) = flc_player::Player::open(&c.flc) else {
                unported("a cinematic's FLC that won't open");
                return;
            };
            // `+1EE20`'s `+16EF2`: the screen as it was faded to black first, unless something before left it so.
            let mut was = self.pending.last().map_or_else(|| screen.clone(), |p| p.frame.clone());
            let black = |&p: &u8| was.palette[usize::from(p) * 3..][..3] == [0; 3];
            if !was.pixels.iter().all(black) {
                transitions::fade(&mut was, &[0; 768], 8, &mut self.pending);
                was.pixels.fill(0);
                self.black_shown(&was);
            }
            let narrated = c.narration.is_some();
            let canvas = vec![0; view::WIDTH * 200];
            self.cinematic = Some(Playing { player, dac: vec![0; 768], canvas, narrated });
            // The heap's header `+2F75A`'s allocation wrote past the narration's block (its FFE0h), over the buffer.
            if let Some(end) = &c.block_end
                && let Some(to) = self.buffer.get_mut(0xFFE0 - 0x4E30..).and_then(|b| b.get_mut(..end.len()))
            {
                to.copy_from_slice(end);
            }
            if let Some(chunk) = &c.first_chunk {
                narration_copied(&mut self.buffer, &self.narration_read, &self.ems_windows, chunk);
            }
        }
        let Some(Playing { player, dac, canvas, narrated }) = self.cinematic.as_mut() else { return };
        let font = interface::Font::named(interface::MENU_FONT);
        let refreshes = (player.flc.speed * 70).div_ceil(1000).max(1);
        // +23090: the clip's bottom A7h while the frames are copied.
        let copied = (CINEMATIC_CLIP_BOTTOM + 1).min(player.flc.height) * player.flc.width.min(view::WIDTH);
        for (i, frame) in c.shown.iter().enumerate() {
            // The last decoded is the one copied (a rewind's first is decoded with AX 0, `+06534`), if it had chunks.
            let mut copy = false;
            for &n in &frame.decoded {
                copy = player.decode(usize::from(n));
            }
            if frame.palette {
                dac.clone_from(&player.palette);
            }
            if copy {
                for (to, &from) in canvas.iter_mut().zip(&player.pixels).take(copied) {
                    if from != 0 {
                        *to = from;
                    }
                }
            }
            if let Some(chunk) = &frame.chunk {
                narration_copied(&mut self.buffer, &self.narration_read, &self.ems_windows, chunk);
            }
            match frame.draw {
                cinematic::Draw::Lines { first, count } => {
                    for i in 0..count {
                        if let Some(line) = c.lines.get(usize::from(first + i)) {
                            font.centred(canvas, line, 0xA0, 0xAA + 10 * i, c.colour);
                        }
                    }
                }
                cinematic::Draw::Cleared => {
                    let (from, to) = (0xA7 * view::WIDTH, ((0xA7 + 0x20) * view::WIDTH).min(canvas.len()));
                    canvas[from..to].fill(0);
                }
                cinematic::Draw::Nothing => {}
            }
            let picture = rrc_runtime::present::Frame {
                width: view::WIDTH,
                height: 200,
                palette: dac.clone(),
                pixels: canvas.clone(),
            };
            // Shown in its pass's order, the screen after it is its last frame, what the pass's rest draws over.
            if c.in_order {
                screen.clone_from(&picture);
            }
            // The last isn't waited for (`+0668F`): it stays while the pass goes on (`cinematic::LEFT`).
            let refreshes = if c.ended && i + 1 == c.shown.len() { 1 } else { refreshes };
            if !frame.cut || *narrated {
                self.pending.push(rrc_runtime::present::Shown::held(picture, refreshes));
            }
        }
        if c.ended {
            if let Some(playing) = self.cinematic.take()
                && !playing.narrated
            {
                self.buffer = playing.canvas;
            }
            // A death's: what follows it, the intro or the menu, comes at once over its last picture (quirk
            // `death_film_cut`; fixed, that is faded to black first, as the vision's first part is).
            if c.before_show && !rrc_runtime::keeps("death_film_cut") {
                let mut last = self.pending.last().map_or_else(|| screen.clone(), |p| p.frame.clone());
                transitions::fade(&mut last, &[0; 768], 8, &mut self.pending);
                last.pixels.fill(0);
                self.black_shown(&last);
                *screen = last;
            }
        }
    }

    /// The screen black after a fade, while the pass loads what it draws next: a picture for less than a refresh (Rrecreate
    /// D181), which a played port holds as long as the original's pass worked behind it (D274).
    fn black_shown(&mut self, frame: &rrc_runtime::present::Frame) {
        self.pending.push(rrc_runtime::present::Shown::held(frame.clone(), 0));
    }

    /// What the pass showed before its drawing: the story's steps, the screen as they left it; a cinematic's frames.
    fn shows(&mut self, scene: &Scene, screen: &mut rrc_runtime::present::Frame) {
        // The player's death's cinematic, then the intro after it.
        if let Some(c) = scene.cinematic.filter(|c| c.before_show) {
            self.cinematic_shown(c, scene, screen);
        }
        if let Some(story) = scene.story {
            let mut shown = std::mem::take(&mut self.pending);
            self.story_shown(story, &mut shown, screen);
            self.pending = shown;
        }
        // The vision's first part (`+1ED0A`), its last frame faded to black (`+1ED36`'s `+16EF2`), over which the second
        // is begun; the buffer's own clear is the pass's record.
        if let Some(first) = scene.cinematic_first {
            self.cinematic_shown(first, scene, screen);
            if let Some(mut last) = self.pending.last().map(|p| p.frame.clone()) {
                transitions::fade(&mut last, &[0; 768], 8, &mut self.pending);
                last.pixels.fill(0);
                self.black_shown(&last);
            }
        }
        if let Some(c) = scene.cinematic.filter(|c| !c.before_show) {
            self.cinematic_shown(c, scene, screen);
        }
    }

    /// A show's pictures (`story.rs`: the start-up's intro, the new game's story), over the screen as it was: an
    /// FLC's frames as Arena's player decodes them, the first with its palette; a picture faded in, or drawn into
    /// the buffer with its palette (`+0582C`) and dissolved to the screen (`+16937`, then `+0946A`); the palette
    /// faded to black. Each shown for its time: a frame the FLC's (the first less, the last less than a refresh when
    /// a picture follows at once), a fade's and a dissolve's steps theirs, a picture its retraces.
    fn story_shown(
        &mut self,
        story: &story::Story,
        shown: &mut Vec<rrc_runtime::present::Shown>,
        screen: &mut rrc_runtime::present::Frame,
    ) {
        // The start-up's intro comes before any screen sized the buffer.
        if self.buffer.len() < view::WIDTH * 200 {
            self.buffer.resize(view::WIDTH * 200, 0);
        }
        let mut player = self.story.take();
        let mut picture = screen.clone();
        for (i, step) in story.shown.iter().enumerate() {
            // The FLC's last frame, a picture read and dissolved over it at once: less than a refresh (Rrecreate D181).
            let fleeting = matches!(story.shown.get(i + 1), Some(story::Step::Picture(..)));
            match step {
                // +16EF6: the palette faded to black over the screen in 8 steps, its end shown for about a refresh
                // (Rrecreate D181), then the buffer cleared and copied to the screen (+16F19).
                story::Step::Black => {
                    transitions::fade(&mut picture, &[0; 768], 8, shown);
                    shown.push(rrc_runtime::present::Shown::held(picture.clone(), 0));
                    self.buffer.fill(0);
                    picture.pixels.fill(0);
                    shown.push(rrc_runtime::present::Shown::held(picture.clone(), 1));
                }
                story::Step::Flc { flc, frame, palette, clip } => {
                    if *frame == 0 || player.is_none() {
                        player = flc_player::Player::open(flc);
                    }
                    let Some(p) = player.as_mut() else {
                        unported("a story's FLC that won't open");
                        return;
                    };
                    p.decode(usize::from(*frame));
                    if *palette {
                        picture.palette.clone_from(&p.palette);
                    }
                    // Decoded into the buffer (+0618F), the picture after it drawn over what it leaves; with
                    // `pointer_drawn`'s 400h over the buffer in the clip, colour 0 left out (+05A6A).
                    match clip {
                        Some(clip) => {
                            flc_over(&mut self.buffer, p, *clip);
                            let n = picture.pixels.len().min(self.buffer.len());
                            picture.pixels[..n].copy_from_slice(&self.buffer[..n]);
                        }
                        None => {
                            picture.pixels.clone_from(&p.pixels);
                            let n = self.buffer.len().min(p.pixels.len());
                            self.buffer[..n].copy_from_slice(&p.pixels[..n]);
                        }
                    }
                    // The first frame isn't waited for: the timer's count, set to 0 as the FLC opened (+06590), runs
                    // through its decoding and the next's, so it is shown its delay (whole timer's ticks, +06594)
                    // less up to a tick, which the port doesn't time: with a delay of one, less than a refresh. The
                    // last isn't waited for either (+06678): its time is what follows, as the questions' colour set
                    // before the next refresh (+22409).
                    // Any other stays the timer's ticks its delay is (54.9 ms each), whatever the file's speed says past them.
                    let delay = p.flc.speed.max(0x37) / 0x37;
                    let by = |frame: u64| frame * u64::from(delay) * 54_925 * 70 / 1_000_000;
                    let refreshes = if fleeting || usize::from(*frame) + 1 == p.flc.frames {
                        0
                    } else if *frame == 0 {
                        ((delay - 1) * 55 * 70) / 1000
                    } else {
                        (by(u64::from(*frame) + 1) - by(u64::from(*frame))).max(1) as u32
                    };
                    shown.push(rrc_runtime::present::Shown::held(picture.clone(), refreshes));
                }
                // Decoded and copied into the buffer, not shown (a key ended it): over it in the clip, colour 0 left
                // out (+05A6A), else the buffer cleared for it (+0942A, +059D8).
                story::Step::Decoded { flc, frame, clip } => {
                    if *frame == 0 || player.is_none() {
                        player = flc_player::Player::open(flc);
                    }
                    let Some(p) = player.as_mut() else {
                        unported("a story's FLC that won't open");
                        return;
                    };
                    if !p.decode(usize::from(*frame)) {
                        continue;
                    }
                    match clip {
                        Some(clip) => flc_over(&mut self.buffer, p, *clip),
                        None => {
                            let n = self.buffer.len().min(p.pixels.len());
                            self.buffer[..n].copy_from_slice(&p.pixels[..n]);
                        }
                    }
                }
                // +05828, +09466: drawn into the buffer and copied, its palette faded in (+05E3E with 12 steps).
                story::Step::Faded(name, retraces) => {
                    interface::picture(&mut self.buffer, &mut picture, name, 0x50);
                    if let Some(target) = interface::img_palette(textures::picture(name)) {
                        transitions::fade(&mut picture, target, 12, shown);
                    }
                    shown.push(rrc_runtime::present::Shown::held(picture.clone(), u32::from(*retraces)));
                }
                // +01393: drawn into the buffer (+0742C, +0582C), dissolved (+16937) and copied (+0946A).
                story::Step::Picture(name, retraces, dissolved) => {
                    interface::picture(&mut self.buffer, &mut picture, name, 0);
                    if *dissolved {
                        let mut seed = self.seed();
                        transitions::dissolve(&mut picture, &self.buffer, &mut seed, shown);
                        self.dissolve_seed = Some(seed);
                    }
                    let n = picture.pixels.len().min(self.buffer.len());
                    picture.pixels[..n].copy_from_slice(&self.buffer[..n]);
                    shown.push(rrc_runtime::present::Shown::held(picture.clone(), u32::from(*retraces)));
                }
            }
        }
        self.story = player;
        *screen = picture;
    }

    /// The dissolve's generator (DS:4B8E): the program's initial value until it was given or used.
    fn seed(&mut self) -> u16 {
        *self.dissolve_seed.get_or_insert_with(|| {
            let bytes = rrc_runtime::original::program().bytes(0x3BA00 + 0x4B8E, 2);
            u16::from_le_bytes([bytes[0], bytes[1]])
        })
    }

    /// The main menu's round (`+010C9`): its picture copied to the screen (`+056CC` with 40h). The sync point is
    /// the poll's top (+17731): the first tick shows the picture alone; a pass that `polled` drew the pointer at
    /// the mouse and copied the buffer to the screen (+077EC, +09466).
    fn main_menu(&mut self, scene: &Scene, frame: &mut rrc_runtime::present::Frame, polled: bool) {
        if self.buffer.len() < view::WIDTH * 200 {
            self.buffer.resize(view::WIDTH * 200, 0);
        }
        interface::main_menu(&mut self.buffer, &mut frame.palette);
        let n = frame.pixels.len().min(self.buffer.len());
        frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
        if polled {
            // The screen is the menu's, copied whole: what another screen (the load screen, left by Esc) kept under the
            // pointer isn't there to be put back (+010E2's `pointer_drawn` & FFFEh).
            self.screen_pointer.forget();
            self.screen_pointer.in_buffer = false;
            self.screen_pointer
                .put(&mut frame.pixels, scene.bar.1, scene.bar.2);
        }
    }

    /// A pass's records drawn in order, to a message box's wait (`Drawn::Wait`): the rest kept for the `message` tick
    /// that answers it.
    fn records(&mut self, records: &[drawn::Drawn], frame: &mut rrc_runtime::present::Frame) {
        let mut records = records.iter();
        while let Some(drawn) = records.next() {
            if matches!(drawn, drawn::Drawn::Wait) {
                self.after_wait = records.cloned().collect();
                return;
            }
            self.drawn(drawn, frame);
        }
    }

    /// What a screen drew, as the original draws it (`drawn::Drawn`).
    fn drawn(&mut self, drawn: &drawn::Drawn, frame: &mut rrc_runtime::present::Frame) {
        use drawn::Drawn;
        if self.buffer.len() < view::WIDTH * 200 {
            self.buffer.resize(view::WIDTH * 200, 0);
        }
        let n = frame.pixels.len().min(self.buffer.len());
        let menu = self.menu.get_or_insert_with(interface::Menu::load);
        let font = menu.font();
        match drawn {
            Drawn::Slots(names) => {
                self.screen_pointer.forget();
                let list = self.slot_list.get_or_insert_with(interface::SlotList::load);
                list.draw(&mut self.buffer, font, names);
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
            }
            // +077EC: the pointer into the buffer at the mouse, what is under it kept; +09466: the buffer copied.
            Drawn::Poll(x, y) => {
                self.screen_pointer
                    .put_on(&mut self.buffer, &mut frame.pixels, (*x, *y), true);
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
            }
            Drawn::TakeOff => self
                .screen_pointer
                .take_off_from(&mut self.buffer, &mut frame.pixels),
            &Drawn::Clear(x, y, w, h) => interface::fill(&mut self.buffer, x, y, w, h, 0),
            &Drawn::Fill(x, y, w, h, colour) => interface::fill(&mut self.buffer, x, y, w, h, colour),
            &Drawn::Keep(x, y, w, h) => {
                self.edit_box = Some(interface::EditBox::keep(
                    &self.buffer,
                    (x, y),
                    (w, h),
                    interface::EDITED_FONT,
                    interface::EDITED,
                ));
            }
            &Drawn::EditorBox {
                at,
                size,
                font,
                colour,
            } => {
                self.edit_box = Some(interface::EditBox::keep(
                    &self.buffer,
                    at,
                    size,
                    font,
                    colour,
                ));
            }
            Drawn::TextBox {
                text,
                flags,
                clip,
                padding,
                font,
                tiles,
                colour,
                current,
            } => {
                // DS:9288: the colour given, which its caller set; or the one the last text drawn left. DS:B038: the
                // tiles given, or those current (none known: a transplant's from a set the port doesn't know, said).
                let colour = &if *current { self.text_colour.unwrap_or(0x9F) } else { *colour };
                self.text_colour = Some(*colour);
                let tiles = &if *tiles == interface::CURRENT_TILES {
                    self.current_tiles.pop_front().unwrap_or(interface::MARBLE)
                } else {
                    *tiles
                };
                let font = self
                    .fonts
                    .entry(*font)
                    .or_insert_with(|| interface::Font::named(*font));
                let clip = *clip;
                let rect = interface::TextBox::rect(
                    font,
                    text,
                    (0, 0),
                    *flags,
                    *padding,
                    clip,
                    0,
                    tiles.size,
                );
                self.text_kept = Some(choice::Kept::of(&self.buffer, rect));
                let boxes = self
                    .text_boxes
                    .entry(tiles.name)
                    .or_insert_with(|| interface::TextBox::of(*tiles));
                // text_box leaves its flags in DS:A84C (`text_blink`).
                (self.text_blink, _) = boxes.draw(
                    &mut self.buffer,
                    font,
                    text,
                    (0, 0),
                    *flags,
                    *padding,
                    *colour,
                    clip,
                    0,
                );
            }
            Drawn::TextBoxEnd => {
                if let Some(kept) = self.text_kept.take() {
                    kept.put_back(&mut self.buffer);
                }
            }
            Drawn::Text {
                text,
                cursor,
                copied,
            } => {
                if let Some(edit) = &self.edit_box {
                    let font = self
                        .fonts
                        .entry(edit.font)
                        .or_insert_with(|| interface::Font::named(edit.font));
                    edit.text(&mut self.buffer, font, text);
                }
                self.edited = (text.clone(), *cursor);
                if *copied {
                    frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
                }
            }
            // Each poll: every 8th of the count the cursor's character XORed, the count on; the buffer copied.
            Drawn::Polls(polls) => {
                for _ in 0..*polls {
                    if self.text_blink & 7 == 0
                        && let Some(edit) = &self.edit_box
                    {
                        let font = self
                            .fonts
                            .entry(edit.font)
                            .or_insert_with(|| interface::Font::named(edit.font));
                        edit.blink(&mut self.buffer, font, &self.edited.0, self.edited.1);
                    }
                    self.text_blink = self.text_blink.wrapping_add(1);
                }
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
            }
            Drawn::Arrow => self.text_blink = 0,
            Drawn::Show => {}
            Drawn::Black => frame.palette.fill(0),
            Drawn::Darkened => {
                transitions::fade(frame, &[0; 768], 8, &mut self.pending);
                self.black_shown(frame);
                self.buffer.fill(0);
                frame.pixels.fill(0);
            }
            Drawn::FadedOut(steps) => {
                transitions::fade(frame, &[0; 768], *steps, &mut self.pending);
                self.black_shown(frame);
            }
            Drawn::Banner(text) => {
                const DS: u32 = 0x3BA00;
                let program = rrc_runtime::original::program();
                let file = |at: u32| texts::name(program.bytes(DS + at, 13));
                let small = self.fonts.entry(DS + 0x4B03).or_insert_with(|| interface::Font::named(DS + 0x4B03)).clone();
                let mut width = small.width(text);
                let (font, y) = if width > 0x118 {
                    let menu =
                        self.fonts.entry(interface::MENU_FONT).or_insert_with(|| interface::Font::named(interface::MENU_FONT)).clone();
                    width = menu.width(text);
                    (menu, 4)
                } else {
                    (small, 3)
                };
                let tiles = (width + 15) >> 4;
                let span = tiles * 16;
                let left = 0xA0u16.wrapping_sub(span >> 1);
                for i in 0..tiles {
                    interface::picture_at(&mut self.buffer, &file(0x4AD8), (left + 16 * i, 0));
                }
                interface::picture_at(&mut self.buffer, &file(0x4AF1), (left.wrapping_sub(5), 0));
                interface::picture_at(&mut self.buffer, &file(0x4AE5), (0xA0 + (span >> 1), 0));
                font.centred(&mut self.buffer, text, 0xA0, y, 0x70);
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
            }
            Drawn::Icons { file, size, at } => {
                let pixels = self.pictures.entry(file.clone()).or_insert_with(|| {
                    texts::game_file(file).unwrap_or_else(|e| panic!("a province's places' picture: {e}"))
                });
                for &(x, y) in at {
                    let place = (x.wrapping_sub(size.0 >> 1) as i16, y.wrapping_sub(size.1 >> 1) as i16);
                    interface::raw_picture(&mut self.buffer, pixels, place, *size);
                }
            }
            Drawn::RegionsKept => self.regions_kept = Some(self.buffer.clone()),
            Drawn::RegionsBack => match &self.regions_kept {
                Some(kept) => self.buffer.clone_from(kept),
                None => unported("a province's map's round with no map kept (a transplant into it)"),
            },
            Drawn::Marked { file, index, x, y } => interface::centred(&mut self.buffer, file, *index, (*x, *y)),
            Drawn::Remapped { x, y, size, from, to } => {
                interface::remapped(&mut self.buffer, (*x, *y), *size, *from, *to)
            }
            Drawn::MapOverlay { map, player, actors } => {
                // +04F72: the buffer's 64 KB segment, row r from offset 80h + r x 140h, its words right to left.
                let mut put = |at: u16, colour: u8| {
                    if let Some(p) = self.buffer.get_mut(usize::from(at)) {
                        *p = colour;
                    }
                };
                for (r, row) in map.chunks(0x80).take(0x80).enumerate() {
                    for (c, &word) in row.iter().enumerate() {
                        if word != 0 {
                            let at = (0x80 + r * 0x140 - c) as u16;
                            put(at, if (word as i16) < 0 { 0x68 } else { 0x64 });
                        }
                    }
                }
                let dot = |(x, y): (u16, u16)| {
                    ((y >> 7).wrapping_mul(0x140)).wrapping_add(0x4000u16.wrapping_sub(x) >> 7).wrapping_add(1)
                };
                put(dot(*player), 0x0D);
                for &a in actors {
                    put(dot(a), 0x61);
                }
            }
            Drawn::PlaceName { text, x, y } => {
                let font = self
                    .fonts
                    .entry(interface::MENU_FONT)
                    .or_insert_with(|| interface::Font::named(interface::MENU_FONT));
                let half = font.width(text) >> 1;
                let mut at = x.wrapping_sub(half);
                if (at as i16) < 0 {
                    at = 2;
                } else if at.wrapping_add(2 * half) >= 0x140 {
                    at = 0x13E_u16.wrapping_sub(2 * half);
                }
                font.draw(&mut self.buffer, text, at.wrapping_add(1), *y, 0xCE);
                font.draw(&mut self.buffer, text, at, *y, 0xDF);
            }
            Drawn::FadedIn(name, steps) => {
                if let Some(target) = interface::img_palette(textures::picture(name)) {
                    transitions::fade(frame, target, *steps, &mut self.pending);
                }
            }
            Drawn::Dissolve => {
                let mut seed = self.seed();
                transitions::dissolve(frame, &self.buffer, &mut seed, &mut self.pending);
                self.dissolve_seed = Some(seed);
                self.dissolved = true;
            }
            Drawn::DissolveIn(rect) => {
                let mut seed = self.seed();
                transitions::dissolve_in(frame, &self.buffer, &mut seed, &mut self.pending, *rect);
                self.dissolve_seed = Some(seed);
                self.dissolved = true;
            }
            Drawn::QuestionPage { lines, top, scroll } => creation::question_page(
                &mut self.buffer,
                self.fonts.entry(interface::TEENY_FONT).or_insert_with(|| interface::Font::named(interface::TEENY_FONT)),
                lines,
                *top,
                *scroll,
            ),
            Drawn::Cleared => self.buffer.fill(0),
            Drawn::MapScroll { scroll, map, over } => {
                // DS:902E's page as +14102 drew it: cleared, the map and what is over it.
                let mut page = vec![0u8; self.buffer.len()];
                let mut unshown = frame.clone();
                interface::picture(&mut page, &mut unshown, map, 0x10);
                interface::picture(&mut page, &mut unshown, over, 0x14);
                creation::map_scrolled(&mut self.buffer, frame, &page, textures::picture(scroll), &mut self.pending);
            }
            Drawn::Journey(days) => {
                let name = |at: u32| texts::name(rrc_runtime::original::program().bytes(0x3BA00 + at, 13));
                self.drawn(&Drawn::Picture(name(0x6C35), 0x24), frame);
                let horse = textures::picture(&name(0x4096));
                creation::journey_shown(&mut self.buffer, frame, horse, *days, &mut self.pending);
            }
            Drawn::Copied | Drawn::RestShown => {
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
                // A dissolve's end, its last pixels copied: what stays while the pass goes on (a file read, a wait), as
                // long as that takes, which may be no refresh (Rrecreate D181, D274).
                if std::mem::take(&mut self.dissolved) {
                    self.pending.push(rrc_runtime::present::Shown::held(frame.clone(), 0));
                }
            }
            // +0541E restores what was under the pointer into the buffer ([A900h]'s segment, +059B5), wherever it was
            // drawn: only the bar's own (+285E9, +286AF) make [A900h] the screen's first.
            Drawn::PointerOff => self.screen_pointer.take_off(&mut self.buffer),
            Drawn::BarPointer(x, y) => self.screen_pointer.put_on(&mut self.buffer, &mut frame.pixels, (*x, *y), false),
            // With 20h (and its palette), faded to it in 12 steps (+056CC's +05E50).
            Drawn::Picture(name, flags) if flags & 0x30 == 0x20 => {
                interface::picture(&mut self.buffer, frame, name, flags | 0x10);
                if let Some(target) = interface::img_palette(textures::picture(name)) {
                    transitions::fade(frame, target, 12, &mut self.pending);
                }
            }
            Drawn::Picture(name, flags) => {
                interface::picture(&mut self.buffer, frame, name, *flags);
            }
            Drawn::Choice(b) => {
                let boxes = self
                    .text_boxes
                    .entry(b.tiles.name)
                    .or_insert_with(|| interface::TextBox::of(b.tiles));
                (self.kept, self.text_blink) = b.draw(&mut self.buffer, boxes);
            }
            Drawn::ChoiceEnd => {
                let kept = std::mem::take(&mut self.kept);
                for k in kept.iter().skip(1).chain(kept.first()) {
                    k.put_back(&mut self.buffer);
                }
            }
            // +05454 draws nothing while the pointer is drawn (one a screen of buttons kept in the buffer): the first
            // poll copies it and its +0541E takes it off; the polls after draw at the mouse (a run kept as its last).
            Drawn::PointerPoll(x, y) => {
                self.screen_pointer
                    .take_off_from(&mut self.buffer, &mut frame.pixels);
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
                self.screen_pointer.draw_on(&mut frame.pixels, *x, *y);
            }
            Drawn::PointerInto(x, y) => {
                self.screen_pointer.put_on(&mut self.buffer, &mut frame.pixels, (*x, *y), true);
            }
            Drawn::CopiedRows { top, rows, instructions } => {
                let (from, to) = (usize::from(*top) * 320, usize::from(top + rows) * 320);
                if let (Some(screen), Some(buffer)) = (frame.pixels.get_mut(from..to), self.buffer.get(from..to)) {
                    screen.copy_from_slice(buffer);
                }
                self.pending.push(rrc_runtime::present::Shown::step(frame.clone(), *instructions));
            }
            Drawn::Stays(instructions) => {
                self.pending.push(rrc_runtime::present::Shown::step(frame.clone(), *instructions));
            }
            // +077EC: taken off where it was, drawn at the mouse into the buffer (what is under it kept), copied.
            Drawn::PointerKept(x, y) => {
                self.screen_pointer
                    .put_on(&mut self.buffer, &mut frame.pixels, (*x, *y), true);
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
            }
            Drawn::KeepScreen => {
                self.screen_kept = Some((self.buffer.clone(), frame.palette.to_vec()));
            }
            Drawn::ScreenBack => {
                if let Some((kept, _)) = &self.screen_kept {
                    let n = kept.len().min(self.buffer.len());
                    self.buffer[..n].copy_from_slice(&kept[..n]);
                }
            }
            // +0A611: the screen's file written (+0A69E), the palette into DS:A39E (+06E3C), DS:9A6E's left.
            Drawn::LevelKept => {
                let palette = self.screen_kept.take().map_or_else(|| frame.palette.to_vec(), |(_, p)| p);
                self.screen_kept = Some((self.buffer.clone(), palette));
                self.level_palette = Some(frame.palette.to_vec());
            }
            Drawn::LevelPaletteBack => {
                let kept = self.level_palette.clone().or_else(|| self.screen_kept.as_ref().map(|(_, p)| p.clone()));
                if let Some(palette) = kept {
                    transitions::fade(frame, &palette, 12, &mut self.pending);
                }
            }
            // The screen's file stays (+0A69E's, which +0A7A0 reads again): only the palette fades back.
            Drawn::PaletteBack => {
                if let Some((_, palette)) = &self.screen_kept {
                    let palette = palette.clone();
                    transitions::fade(frame, &palette, 12, &mut self.pending);
                }
            }
            Drawn::Lines { colour, lines } => {
                for &(from, to) in lines {
                    interface::line(&mut self.buffer, from, to, *colour);
                }
            }
            Drawn::PointerForgotten => self.screen_pointer.forget(),
            Drawn::MainMenu => {}
            Drawn::PicturePlaced(name, x, y) => interface::picture_at(&mut self.buffer, name, (*x, *y)),
            Drawn::Block { x, y, size, pixels } => {
                for (row, src) in pixels.chunks(usize::from(size.0).max(1)).take(usize::from(size.1)).enumerate() {
                    let at = (usize::from(*y) + row) * view::WIDTH + usize::from(*x);
                    if let Some(dst) = self.buffer.get_mut(at..at + src.len()) {
                        dst.copy_from_slice(src);
                    }
                }
            }
            Drawn::PanelKept { at, size } => {
                self.panel_kept = Some((*at, *size, choice::Kept::of(&self.buffer, [at.0, at.1, size.0, size.1])));
            }
            &Drawn::PanelCell(x, y) => {
                if let Some((at, size, kept)) = &self.panel_kept {
                    interface::panel_cell(&mut self.buffer, kept, (*at, *size), (x, y));
                }
            }
            Drawn::RightText { font, colour, text, x, y } => {
                let font = self.fonts.entry(*font).or_insert_with(|| interface::Font::named(*font));
                font.right(&mut self.buffer, text, *x, *y, *colour);
            }
            Drawn::NameKept => self.name_kept = Some(choice::Kept::of(&self.buffer, [0x45, 0x30, 0x83, 9])),
            Drawn::NameBack => {
                if let Some(kept) = &self.name_kept {
                    kept.put_back(&mut self.buffer);
                }
            }
            Drawn::MenuKept => self.menu_kept = self.buffer.clone(),
            Drawn::LogKept => self.log_kept = self.buffer.clone(),
            Drawn::LogBack => {
                let n = self.log_kept.len().min(self.buffer.len());
                self.buffer[..n].copy_from_slice(&self.log_kept[..n]);
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
            }
            Drawn::MenuBack => {
                let n = self.menu_kept.len().min(self.buffer.len());
                self.buffer[..n].copy_from_slice(&self.menu_kept[..n]);
                interface::palette_file(frame, "PAL.COL");
                self.screen_pointer.take_off_from(&mut self.buffer, &mut frame.pixels);
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
            }
            Drawn::KeepBuffer => self.whole = self.buffer.clone(),
            Drawn::PutBackBuffer => {
                let n = self.whole.len().min(self.buffer.len());
                self.buffer[..n].copy_from_slice(&self.whole[..n]);
            }
            // The map drawn over the pointer: what was under it is forgotten (DS:A888 & FDh).
            Drawn::AutomapCells(cells) => {
                cells.draw(&mut self.buffer);
                self.automap_pointer = None;
            }
            Drawn::AutomapPointer(mouse, [left, top, right, bottom]) => {
                let clip = view::Clip { left: *left, top: *top, right: *right, bottom: *bottom };
                interface::automap_pointer(&mut self.buffer, &mut self.automap_pointer, *mouse, &clip);
            }
            Drawn::AutomapPointerBack => {
                if let Some(kept) = self.automap_pointer.take() {
                    kept.put_back(&mut self.buffer);
                }
            }
            Drawn::Centred {
                font,
                text,
                x,
                y,
                colour,
            } => {
                let font = self
                    .fonts
                    .entry(*font)
                    .or_insert_with(|| interface::Font::named(*font));
                font.centred(&mut self.buffer, text, *x, *y, *colour);
                // The original's texts are drawn in DS:9288, which their callers set: a box after them in the current
                // colour takes theirs.
                self.text_colour = Some(*colour);
            }
            Drawn::BarKept => self.bar_kept = Some(choice::Kept::of(&self.buffer, [0x0B, 0x91, 0x12A, 0x1F])),
            Drawn::BarBack => {
                self.screen_pointer
                    .take_off_from(&mut self.buffer, &mut frame.pixels);
                if let Some(kept) = &self.bar_kept {
                    kept.put_back(&mut self.buffer);
                }
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
            }
            Drawn::PictureAt(name, x, y) => {
                interface::picture_at(&mut self.buffer, name, (*x, *y));
                frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
            }
            Drawn::ListOpen(spec) => {
                self.list_kept = Some((
                    choice::Kept::of(&self.buffer, spec.region(3)),
                    choice::Kept::of(&self.buffer, spec.region(2)),
                ));
            }
            Drawn::ListRows {
                spec,
                texts,
                font,
                colours,
                rows,
                thumb,
            } => self.list_rows(*spec, (texts, *font, *colours), rows, thumb),
            Drawn::Texts {
                font,
                colour,
                texts,
            } => {
                let font = self
                    .fonts
                    .entry(*font)
                    .or_insert_with(|| interface::Font::named(*font));
                for (x, y, text) in texts {
                    font.draw(&mut self.buffer, text, *x, *y, *colour);
                }
                self.text_colour = Some(*colour);
            }
            Drawn::Figure(f) => interface::figure(&mut self.buffer, frame, f),
            Drawn::Palette(name) => interface::palette_file(frame, name),
            Drawn::SkyColours { file, at } => {
                if let Some(file) = file {
                    self.sky_block = Some(interface::sky_table(file));
                }
                match &self.sky_block {
                    Some(block) => interface::sky_colours(frame, block, *at),
                    None => crate::unported(
                        "the sky's colours from DS:43C0's block before a file is read into it: what the heap held",
                    ),
                }
            }
            // Taken before the view is drawn (`light_block_blend`, `light_fog`).
            Drawn::BlendColours(..) | Drawn::DarkTable { .. } | Drawn::LightTables { .. } => {}
            Drawn::Colour { index, rgb } => {
                let at = usize::from(*index) * 3;
                if let Some(to) = frame.palette.get_mut(at..at + 3) {
                    to.copy_from_slice(rgb);
                }
            }
            &Drawn::Arrows(y) => interface::arrows(&mut self.buffer, y),
            Drawn::KeepPage => self.page_kept = Some(choice::Kept::of(&self.buffer, PAGE_BLOCK)),
            Drawn::KeepHead => self.head_kept = Some(choice::Kept::of(&self.buffer, HEAD_BLOCK)),
            Drawn::KeepList => self.list_region_kept = Some(choice::Kept::of(&self.buffer, LIST_BLOCK)),
            Drawn::KeepMessage => self.message_region_kept = Some(choice::Kept::of(&self.buffer, MESSAGE_BLOCK)),
            Drawn::MessagePutBack => {
                if let Some(k) = &self.message_region_kept {
                    k.put_back(&mut self.buffer);
                }
            }
            Drawn::ListPutBack => {
                if let Some(k) = &self.list_region_kept {
                    k.put_back(&mut self.buffer);
                }
            }
            Drawn::HeadPutBack => {
                if let Some(k) = &self.head_kept {
                    k.put_back(&mut self.buffer);
                }
            }
            Drawn::Face(faces, n) => interface::face(&mut self.buffer, faces, *n),
            Drawn::Piece(p) => interface::piece(&mut self.buffer, p),
            Drawn::Through { x, y, size, table } => interface::through(&mut self.buffer, (*x, *y), *size, table),
            Drawn::ViewStart { camera, .. } => self.camera = Some(*camera),
            Drawn::Compass | Drawn::Weapon | Drawn::Hotkeys | Drawn::ViewNext => {}
            Drawn::Wait => {}
            Drawn::Stops => self.stopped = Some((frame.clone(), self.pending.len())),
            // A dissolve's end is on the screen already (`Copied`), for as long as the wait takes: less than a refresh where
            // its key was in the queue (kaeltemple's tick 818).
            Drawn::Held => {
                if self.pending.last().is_none_or(|last| last.frame != *frame) {
                    self.pending.push(rrc_runtime::present::Shown::held(frame.clone(), 1));
                }
            }
            Drawn::Tiles(_) => {}
            Drawn::Interface {
                no_spells,
                name,
                status,
                faces,
                face,
                gauges,
            } => interface::interface(
                &mut self.buffer,
                &mut frame.pixels,
                *no_spells,
                name,
                *status,
                (faces, *face),
                gauges,
            ),
            Drawn::KeepArrows => {
                self.arrows_kept = Some(choice::Kept::of(&self.buffer, ARROWS_BLOCK))
            }
            Drawn::PagePutBack => {
                if let Some(k) = &self.page_kept {
                    k.put_back(&mut self.buffer);
                }
            }
            Drawn::ArrowsPutBack => {
                if let Some(k) = &self.arrows_kept {
                    k.put_back(&mut self.buffer);
                }
            }
            Drawn::ListEnd(spec) => {
                if let Some((list, bar)) = self.list_kept.take() {
                    if spec.flags() & 1 != 0 {
                        list.put_back(&mut self.buffer);
                    }
                    if spec.region(2)[2] != 0 {
                        bar.put_back(&mut self.buffer);
                    }
                }
            }
            // +1730C: the box drawn into the buffer (+0965A: flags 4007h, padding 5, in DS:9288's colour), shown
            // through the dissolve (+16937, which ends as the buffer: left out) and copied (+09466).
            Drawn::Message(at, colour, clip) => {
                let text = rrc_runtime::original::program().bytes(*at, 256);
                let text = &text[..text.iter().position(|&b| b == 0).unwrap_or(text.len())];
                let boxes = self.text_box.get_or_insert_with(interface::TextBox::load);
                (self.text_blink, _) = boxes.draw(
                    &mut self.buffer,
                    font,
                    text,
                    (0, 0),
                    MESSAGE_BOX,
                    5,
                    *colour,
                    *clip,
                    0,
                );
                // `pointer_drawn`'s bit 0 cleared after it (+17308 with input_flags & 800h): a take-off after leaves the
                // pointer where it is.
                self.screen_pointer.forget();
            }
        }
    }

    /// `+31FE8`: the list's region put back, its rows from the top (left-aligned a column in, centred with the
    /// spec's 1000h, from the right with 2000h), each in the spec's colour (+28h; past the texts' count +2Bh's); the
    /// selected row remapped (`+32174`: DS:B80E), and the arrows (DS:B90E). Then the bar (`+3228F`): its region put
    /// back, the thumb filled (+2Eh) and edged (+2Ch left and bottom, +2Dh right and top, `+07338`'s lines).
    fn list_rows(
        &mut self,
        spec: listbox::Spec,
        (texts, font, colours): (&[Vec<u8>], u32, [u8; 5]),
        rows: &[u16],
        thumb: &[u16],
    ) {
        let (highlight, normal) = list_tables();
        let (highlight, normal) = (&highlight[..], &normal[..]);
        let font = self
            .fonts
            .entry(font)
            .or_insert_with(|| interface::Font::named(font));
        let row = u16::from(font.byte(0));
        let list = spec.region(3);
        if let Some((kept, _)) = &self.list_kept {
            kept.put_back(&mut self.buffer);
        }
        let r = |i: usize| rows.get(i).copied().unwrap_or(0);
        let (shown, selected, top, total) = (r(0), r(1), r(2), r(3));
        let mut colour = colours[0];
        let mut left = texts.len();
        if left == 0 {
            colour = colours[1];
        }
        let flags = spec.flags();
        let mut x = list[0];
        if flags & 0x1000 != 0 {
            x = x.wrapping_add(list[2] >> 1);
        } else if flags & 0x2000 != 0 {
            x = x.wrapping_add(list[2]);
        }
        if flags & 0x3000 == 0 {
            x = x.wrapping_add(1);
        }
        let mut y = list[1].wrapping_add(1);
        // +3213E: past the texts' count, +2Bh's colour.
        let mut next = |colour: &mut u8| {
            left = left.wrapping_sub(1);
            if left == 0 {
                *colour = colours[1];
            }
        };
        for _ in 0..top {
            next(&mut colour);
        }
        let n = total.wrapping_sub(top).min(shown);
        for i in 0..usize::from(n) {
            // A row the port has no text for (its texts not made: noted where they are) draws nothing.
            let Some(text) = texts.get(usize::from(top) + i) else {
                next(&mut colour);
                y = y.wrapping_add(row);
                continue;
            };
            // +32072: the row's segments to their codes; the last, to its NUL, the list's own draw (DS:+41h).
            let last = list_row_segments(font, &mut self.buffer, text, (list[0], list[2]), y, &mut colour);
            match flags & 0x3000 {
                0x1000 => font.centred(&mut self.buffer, last, x, y, colour),
                0x2000 => font.right(&mut self.buffer, last, x, y, colour),
                _ => font.draw(&mut self.buffer, last, x, y, colour),
            }
            next(&mut colour);
            y = y.wrapping_add(row);
        }
        let at = list[1]
            .wrapping_add(1)
            .wrapping_add(selected.wrapping_sub(top).wrapping_mul(row));
        interface::remap(&mut self.buffer, [list[0], at, list[2], row], highlight);
        for arrow in [spec.region(0), spec.region(1)] {
            if arrow[2] != 0 {
                interface::remap(&mut self.buffer, arrow, normal);
            }
        }
        let bar = spec.region(2);
        if bar[2] == 0 || thumb.len() < 4 {
            return;
        }
        if let Some((_, kept)) = &self.list_kept {
            kept.put_back(&mut self.buffer);
        }
        let (tx, ty, tw, th) = (thumb[0], thumb[1], thumb[2], thumb[3]);
        interface::fill(&mut self.buffer, tx, ty, tw, th, colours[4]);
        let bottom = ty.wrapping_add(th).wrapping_sub(1);
        let (lit, shade) = (colours[2], colours[3]);
        interface::line(&mut self.buffer, (tx, ty), (tx, bottom), lit);
        interface::line(
            &mut self.buffer,
            (tx, bottom),
            (tx.wrapping_add(tw), bottom),
            lit,
        );
        let right = tx.wrapping_add(tw).wrapping_sub(1);
        interface::line(&mut self.buffer, (right, bottom), (right, ty), shade);
        interface::line(
            &mut self.buffer,
            (right, ty),
            (tx.wrapping_sub(1), ty),
            shade,
        );
    }

    /// `+05011`, the world's pass after the command keys (+04C7B): the effect's text at the view's bottom less 0Bh, in
    /// DS:102C's font centred on x A0h in FDh, then a column right in FCh.
    fn effect_drawn(&mut self, scene: &Scene) {
        // +04C03 before it: the hit's cross hatch, colour 8Ah into the buffer's first 146 rows on every other
        // column, the odd ones on the rows the count down from 146 leaves odd.
        if scene.hatched {
            for row in 0..0x92usize {
                let first = (0x92 - row) & 1;
                for column in (first..320).step_by(2) {
                    if let Some(p) = self.buffer.get_mut(row * 320 + column) {
                        *p = 0x8A;
                    }
                }
            }
        }
        if let Some(text) = &scene.effect {
            let y = scene.level.view_rect.get(3).copied().unwrap_or(0).wrapping_sub(0x0B);
            let menu = self.menu.get_or_insert_with(interface::Menu::load);
            menu.font().centred(&mut self.buffer, text, 0xA0, y, 0xFD);
            menu.font().centred(&mut self.buffer, text, 0xA1, y, 0xFC);
        }
    }

    /// What the world's pass draws after the hotkeys: the pointer in the view, the view's rectangle copied to the
    /// screen; and the compass at the pass's end angle where a screen closed (`compass`: a play pass drew it already).
    /// `input_frame`'s mouse zones (+28542): the pointer on the screen moved to the mouse on the bar, or taken off it;
    /// where the mouse was as they ran.
    fn bar_pointer(&mut self, scene: &Scene, frame: &mut rrc_runtime::present::Frame) {
        match (scene.bar.0, scene.bar_at.0, scene.bar_at.1) {
            (1, x, y) => self.screen_pointer.put_on(&mut self.buffer, &mut frame.pixels, (x, y), false),
            (2, _, _) => self.screen_pointer.leave_bar(&mut self.buffer, &mut frame.pixels),
            _ => {}
        }
    }

    /// The status (`key_s_action`), at its place in the pass (`from_bar`: input_frame's end; else the hotkeys'): its box
    /// into the buffer and the buffer copied; the pass waits in it and goes on.
    fn status_drawn(&mut self, scene: &Scene, from_bar: bool, frame: &mut rrc_runtime::present::Frame) {
        let Some(status) = scene.status_box.as_ref().filter(|s| s.from_bar == from_bar) else { return };
        self.drawn(
            &drawn::Drawn::TextBox {
                text: status.text.clone(),
                flags: 6,
                clip: status.clip,
                padding: 5,
                font: interface::MENU_FONT,
                tiles: interface::MARBLE,
                colour: 0xFC,
                current: false,
            },
            frame,
        );
        let n = frame.pixels.len().min(self.buffer.len());
        frame.pixels[..n].copy_from_slice(&self.buffer[..n]);
        // As copied while its waits went on: a picture between ticks (Rrecreate D269: status's tick 7, 221
        // refreshes).
        if scene.status_held {
            self.pending.push(rrc_runtime::present::Shown::held(frame.clone(), 1));
        }
    }

    /// What the world's pass going on after a screen's poll drew (`drawn`, in its order): at the compass's place, the
    /// weapon where the pass drew it after the screen, then the compass.
    fn drawn_after_poll(
        &mut self,
        scene: &Scene,
        drawn: &[drawn::Drawn],
        frame: &mut rrc_runtime::present::Frame,
    ) {
        for d in drawn {
            if matches!(d, drawn::Drawn::Compass) {
                if scene.modal != Modal::World || scene.after_exit {
                    self.weapon_drawn(scene);
                }
                if scene.after_exit {
                    self.over_view(scene);
                }
                let compass = self.compass.get_or_insert_with(interface::Compass::load);
                compass.draw(&mut self.buffer, scene.angle, scene.state, scene.level.peaceful);
            } else if !(scene.after_exit && matches!(d, drawn::Drawn::BarPointer(..))) {
                // The zones' pointer after the screen's read back: `bar_pointer`'s.
                self.drawn(d, frame);
            }
        }
    }

    /// What the command keys draw over the view after the weapon, before the hotkeys: the keys carried (`+04D2F`), the
    /// cell's message (`+00550`), the status line's text (`+00511`).
    fn over_view(&mut self, scene: &Scene) {
        let level = scene.level;
        let rect = |i: usize| level.view_rect.get(i).copied().unwrap_or(0);
        self.keys
            .get_or_insert_with(interface::KeyPictures::load)
            .draw(&mut self.buffer, scene.keys);
        if let Some(m) = scene.message {
            let texts = texts::level_memory(level);
            let menu = self.menu.get_or_insert_with(interface::Menu::load);
            let top = rect(3).wrapping_sub(m.height);
            interface::message(
                &mut self.buffer,
                menu.font(),
                &texts,
                m.text.wrapping_sub(level.texts_offset),
                top,
            );
        }
        // The status line's text (+00511): in DS:102C's font, centred on x A0h at row 14h in 70h, then a column
        // right in 9Fh. Its text is the program's; one the pass formatted (DS:7979) isn't ported.
        if let Some(at) = scene.status {
            {
                let bytes = if at == scene.status_own.0 {
                    scene.status_own.1.as_slice()
                } else {
                    rrc_runtime::original::program().bytes(0x3BA00 + u32::from(at), 80)
                };
                let text = &bytes[..bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len())];
                let menu = self.menu.get_or_insert_with(interface::Menu::load);
                menu.font()
                    .centred(&mut self.buffer, text, 0xA0, 0x14, 0x70);
                menu.font()
                    .centred(&mut self.buffer, text, 0xA1, 0x14, 0x9F);
                self.text_colour = Some(0x9F);
            }
        }
    }

    fn after_hotkeys(&mut self, scene: &Scene, frame: &mut rrc_runtime::present::Frame, compass: bool) {
        let (level, clip) = (scene.level, view_clip(scene.level));
        if compass {
            let compass = self.compass.get_or_insert_with(interface::Compass::load);
            compass.draw(&mut self.buffer, scene.angle, scene.state, level.peaceful);
        }
        // +04C86: the companions' faces, every pass.
        interface::party_faces(&mut self.buffer, &scene.faces);
        interface::pointer(&mut self.buffer, movement::arrows(), scene.pointer, &clip);
        view::copy(&self.buffer, &mut frame.pixels, &clip, scene.view_shift);
    }
}

/// A screen the world's pass opens after its view (the hotkeys', a click's, the level's check's) and stops in: what
/// it draws comes after the view.
fn stops_in_screen(modal: Modal) -> bool {
    matches!(
        modal,
        Modal::WorldMap
            | Modal::Store
            | Modal::Tavern
            | Modal::Temple
            | Modal::Guild
            | Modal::Spells
            | Modal::Logbook
            | Modal::Camp
            | Modal::Sheet
            | Modal::Automap
            | Modal::LevelUp
            | Modal::Loot
            | Modal::Riddle
    )
}

/// A message box drawn and taken off in a pass (`+1730C`'s records, `Arena::boxed_message`): from its box to the
/// dissolves and copies after its end, or to the stop of a pass that waits in it (`Drawn::Stops`, before the view after
/// `Drawn::ViewNext`).
fn message_box(drawn: &[drawn::Drawn]) -> Option<std::ops::Range<usize>> {
    let boxed = drawn.iter().position(|d| matches!(d, drawn::Drawn::TextBox { .. }))?;
    // A room's rest's screen copied before its box (`Drawn::RestShown`) is the box's.
    let start = boxed - usize::from(boxed > 0 && matches!(drawn[boxed - 1], drawn::Drawn::RestShown));
    let ends = |d: &drawn::Drawn| matches!(d, drawn::Drawn::TextBoxEnd | drawn::Drawn::Stops | drawn::Drawn::ViewNext);
    let end = start + drawn[start..].iter().position(ends)?;
    let after =
        drawn[end + 1..].iter().take_while(|d| matches!(d, drawn::Drawn::Dissolve | drawn::Drawn::Copied)).count();
    Some(start..end + 1 + after)
}

/// Whether a pass played live waits where a message box was taken off, the click that answered it still down (+1738A), and the
/// view is to be shown whole there: quirk `message_off_bare`, fixed; kept, it is on the screen without the compass and the
/// pointer until then.
fn click_waited_bare(drawn: &[drawn::Drawn]) -> bool {
    let [before @ .., drawn::Drawn::Stops] = drawn else { return false };
    let copies = |d: &&drawn::Drawn| matches!(d, drawn::Drawn::Dissolve | drawn::Drawn::Copied);
    let off = before.iter().rev().find(|d| !copies(d));
    matches!(off, Some(drawn::Drawn::TextBoxEnd)) && !rrc_runtime::keeps("message_off_bare")
}

/// The port, with what is `beside` it (Rrecreate D303, D309): a comparison's run, or played (from power-on, or `play --start
/// DIR`, from where `rrc start` left the original).
pub fn main(beside: impl Into<rrc_platform::mods::Beside<Arena, Screen>>) -> std::process::ExitCode {
    rrc_platform::main("The Elder Scrolls I: Arena", None, beside)
        .unwrap_or_else(rrc_runtime::main_drawn::<Arena, Screen>)
}

/// A message box's look's colour that asks for the colour texts are drawn in as it is (DS:9288: `Drawn::TextBox`'s
/// `current`), a value no box's own colour has.
pub(crate) const CURRENT_COLOUR: u8 = 0xFF;

/// What a message box (`+1730C`) draws and waits with, for code that holds the Arena's parts (a click in the view, a
/// pick) as well as the Arena's own (`Arena::boxed_message_in`): the pass's drawing, its unanswered waits
/// (`Arena::message_waits`) and the clip it is centred on (`clip_rect` then).
pub(crate) struct Boxes<'a> {
    pub drawn: &'a mut Vec<drawn::Drawn>,
    pub waits: &'a mut u8,
    pub clip: [u16; 4],
}

impl Boxes<'_> {
    /// `+1730C`: once the mouse buttons are up (+17325), drawn into the buffer (`text_box`, flags 4007h, padding 5) over
    /// what it keeps, centred on the clip; the dissolve (`+16937`, unless `player_flags` & 2: F4's pixelation off) and
    /// the copy; there it stays with `input_flags` & 800h (+173AC); else until a key or a button (`message_wait`,
    /// +16E76: unanswered in the pass it waits there, `Drawn::Wait`, for a `message` tick); taken off as soon as one is
    /// down, the dissolve, the copies; then the buttons up again (+1738A).
    pub(crate) fn message(
        &mut self,
        player_flags: u16,
        (mouse, movement): (&mut movement::Mouse, &mut movement::Movement),
        tick: &Tick,
        text: Vec<u8>,
        (font, tiles, colour): (u32, interface::Tiles, u8),
    ) {
        let dissolve = |drawn: &mut Vec<drawn::Drawn>| {
            if transitions::pixelated(player_flags) {
                drawn.push(drawn::Drawn::Dissolve);
            }
        };
        clicks::box_buttons_up(mouse, movement, tick);
        clicks::empty_key_queue(tick);
        self.drawn.push(drawn::Drawn::TextBox {
            text,
            flags: 0x4007,
            clip: self.clip,
            padding: 5,
            font,
            tiles,
            colour,
            current: colour == CURRENT_COLOUR,
        });
        dissolve(self.drawn);
        self.drawn.push(drawn::Drawn::Copied);
        if movement.input_flags & 0x800 != 0 {
            return;
        }
        // Played live, the keys pressed as it dissolved in are none of the wait's, which empties their queue.
        tick.inputs.worked();
        let (answered, waited) = clicks::key_or_click_waited(mouse, movement, tick);
        if !answered {
            self.drawn.push(drawn::Drawn::Wait);
            *self.waits = self.waits.saturating_add(1);
        } else if waited {
            // The box shows as copied while waited on: a picture between ticks (Rrecreate D269: cast's tick 10, "Not
            // enough spell points..." held 266 refreshes; D274: dissolved in too, journey's tick 12).
            self.drawn.push(drawn::Drawn::Held);
        }
        self.drawn.push(drawn::Drawn::TextBoxEnd);
        dissolve(self.drawn);
        self.drawn.extend([drawn::Drawn::Copied, drawn::Drawn::Copied]);
        // Played live, what the pass reads after it is after the box has dissolved: the Esc that closed it is let go by
        // then (roomvision: else the hotkeys after it open the game menu).
        tick.inputs.worked();
        clicks::box_buttons_up(mouse, movement, tick);
    }
}

/// The screen's clip (+09A98 with 0, 0, 140h, C8h).
/// `+050B9`'s emptying, of `map` by `level`'s keeper and people (`Arena::house_emptied`; `+25D0A` ends with it too).
pub(crate) fn house_emptied_in(map: &mut [u16], level: &Level) {
    let keeper = level.keeper_flat;
    let people: Vec<u8> = level.creature_flats.iter().skip(51).take(8).copied().collect();
    for cell in map.iter_mut().take(0x4000) {
        let low = *cell as u8;
        if *cell >> 12 == 8 && (low == keeper || people.contains(&low)) {
            *cell = 0;
        }
    }
}

fn screen_clip() -> Vec<u16> {
    interface::SCREEN_CLIP.to_vec()
}

/// A path the port doesn't have yet: the comparison shows where it matters.
fn unported(what: &str) {
    rrc_runtime::note(what);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up font: one row high, each character one pixel, its leftmost.
    fn dot_font() -> interface::Font {
        let mut bytes = vec![1u8; 0x5F + 0x7F * 2];
        bytes[0] = 1;
        for c in 0..0x7F {
            bytes[0x5F + 2 * c] = 0;
            bytes[0x5F + 2 * c + 1] = 0x80;
        }
        interface::Font::from_bytes(bytes)
    }

    /// `+32072`: 9 and three digits a segment's x, 0Ah drawing it a pixel on; the last segment left for the list's own
    /// draw.
    #[test]
    fn a_list_row_s_columns_are_its_codes() {
        let font = dot_font();
        let mut buffer = vec![0u8; 320 * 200];
        let mut colour = 7;
        let last = list_row_segments(&font, &mut buffer, b"\t031Dagger\n\t2011\n1 gp", (20, 280), 10, &mut colour);
        assert_eq!(last, b"1 gp");
        assert_eq!(&buffer[10 * 320 + 32..10 * 320 + 38], [7; 6], "Dagger from 32");
        assert_eq!((buffer[10 * 320 + 31], buffer[10 * 320 + 202]), (0, 7), "1 at 202");
    }

    /// Quirk `message_off_bare`, a pass played live that waits for a click's button: shown whole once its box is off, fixed.
    #[test]
    fn a_view_a_message_was_taken_off_both_ways() {
        use drawn::Drawn::{Compass, Copied, Dissolve, Stops, TextBoxEnd, Wait};
        let off = [Compass, TextBoxEnd, Dissolve, Copied, Copied, Stops];
        assert!(!click_waited_bare(&off));
        rrc_runtime::fix("message_off_bare");
        assert!(click_waited_bare(&off));
        for other in [&off[..5], &[Compass, Copied, Stops], &[TextBoxEnd, Copied, Wait, Stops]] {
            assert!(!click_waited_bare(other), "{other:?}");
        }
    }

    /// Quirk `list_row_colour_stack`: kept, the row goes astray (nothing drawn of it); fixed, the colour set and the
    /// scan going on after the code.
    #[test]
    fn a_list_row_s_colour_code_both_ways() {
        let font = dot_font();
        let mut buffer = vec![0u8; 320 * 200];
        let mut colour = 7;
        let text = b"AB\x01\xC0CD";
        assert_eq!(list_row_segments(&font, &mut buffer, text, (20, 280), 10, &mut colour), b"");
        assert_eq!(colour, 7);
        rrc_runtime::fix("list_row_colour_stack");
        assert_eq!(list_row_segments(&font, &mut buffer, text, (20, 280), 10, &mut colour), b"CD");
        assert_eq!(colour, 0xC0);
    }
}
