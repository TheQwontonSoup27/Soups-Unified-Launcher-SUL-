//! The commands about the picture that a game has: Steam's, an official one from IGDB, fan art from SteamGridDB, or one of the
//! owner's own.
//!
//! Whatever the owner picks lies in SUL's folder for the pictures of that game, so it stays when Steam throws its picture away or a
//! website takes one down. The page never names a file on this PC: it can ask only for what [`PicturesView`] offered it, and for the
//! fan art that `fan_art_of` offered.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sul_core::Error;
use sul_launcher::own_pictures::{InFolder, kept_as};
use sul_launcher::pictures::{self, Shape, SteamPicture};
use sul_launcher::service::GameView;
use sul_net::{OnlineGame, Problem, Shows, Size};
use tauri::State;
use tauri::ipc::{InvokeBody, Request, Response};

use crate::commands::{AppState, answer, blocking, told};

/// One of the pictures that a game can have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case")]
pub enum Which {
    /// It lies in SUL's folder for the pictures of the game.
    Own {
        file: String,
    },
    Steam {
        file: String,
    },
    Igdb {
        id: String,
    },
    /// From SteamGridDB, by its number there.
    FanArt {
        id: u64,
    },
    /// The game has it, but it lies somewhere else: older versions of SUL took any file.
    Elsewhere,
}

impl Which {
    /// Whether a file in the folder of a game is the copy that SUL made of this picture. Its name says so.
    fn is_copied_as(&self, file: &str) -> bool {
        match self {
            Self::Steam { file: name } => kept_as("steam", name) == file,
            Self::Igdb { id } => kept_as("igdb", &format!("{id}.jpg")) == file,
            Self::FanArt { id } => fan_art(file) == Some(*id),
            Self::Own { .. } | Self::Elsewhere => false,
        }
    }
}

/// The number that a picture has on SteamGridDB, if a file in the folder of a game is SUL's copy of one.
fn fan_art(file: &str) -> Option<u64> {
    let (id, ending) = file
        .strip_prefix(&kept_as("steamgriddb", ""))?
        .split_once('.')?;
    let whole = id.bytes().all(|sign| sign.is_ascii_digit()) && !ending.contains('.');
    whole.then(|| id.parse().ok())?
}

/// What a picture was made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum MadeFor {
    Steam(Shape),
    Igdb(Shows),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tile {
    which: Which,
    /// Nobody knows it of the owner's own pictures.
    shows: Option<MadeFor>,
}

/// Where the picture comes from that a game has when the owner chose none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Automatic {
    Steam,
    Igdb,
}

/// Whether there are pictures from IGDB, and if not, why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Official {
    Here,
    NoKey,
    /// It is a game for adults, and the owner wants those left out.
    LeftOut,
    /// The owner has to say first which game on IGDB it is.
    Unclear,
    Nothing,
}

/// The pictures that a game can have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PicturesView {
    /// The one that the owner picked, if there still is one.
    chosen: Option<Which>,
    automatic: Option<Automatic>,
    /// The owner's own first, and last the fan art that the game had once.
    tiles: Vec<Tile>,
    /// How many files in the folder of the game are no pictures that SUL can show.
    others: usize,
    online: Official,
}

impl AppState {
    fn pictures_view(&self, game: &GameView) -> Result<PicturesView, String> {
        let mut offered = self.offered_by_steam(game);
        let (of_igdb, online) = self.offered_by_igdb(game);
        offered.extend(of_igdb);
        let InFolder { pictures, others } = self.own_pictures.list(&game.id).map_err(words)?;
        for id in pictures.iter().filter_map(|name| fan_art(name)) {
            let one = Tile {
                which: Which::FanArt { id },
                shows: None,
            };
            if !offered.contains(&one) {
                offered.push(one);
            }
        }
        // A copy of what is offered anyway would only be the same picture again.
        let original = |name: &str| {
            let mut all = offered.iter().map(|tile| &tile.which);
            all.find(|which| which.is_copied_as(name))
        };
        let chosen = self.chosen_picture(&game.id).map(|file| {
            let Some(file) = self.own_pictures.name_of(&game.id, &file) else {
                return Which::Elsewhere;
            };
            original(&file).cloned().unwrap_or(Which::Own { file })
        });
        let elsewhere = chosen.clone().filter(|which| *which == Which::Elsewhere);
        let own = pictures.into_iter().filter(|name| original(name).is_none());
        let own = own.map(|file| Which::Own { file });
        let mut tiles: Vec<_> = elsewhere
            .into_iter()
            .chain(own)
            .map(|which| Tile { which, shows: None })
            .collect();
        tiles.extend(offered);
        Ok(PicturesView {
            chosen,
            automatic: self.automatic_picture(game).map(|(from, _)| from),
            tiles,
            others,
            online,
        })
    }

    fn offered_by_steam(&self, game: &GameView) -> Vec<Tile> {
        let of_steam = |app| Some(self.steam_pictures()?.all(app));
        let all = game.steam_app_id.and_then(of_steam).unwrap_or_default();
        let tile = |one: SteamPicture| Tile {
            which: Which::Steam { file: one.name },
            shows: Some(MadeFor::Steam(one.shape)),
        };
        all.into_iter().map(tile).collect()
    }

    fn offered_by_igdb(&self, game: &GameView) -> (Vec<Tile>, Official) {
        let Ok(online) = self.online() else {
            return (Vec::new(), Official::Nothing);
        };
        let all = match online.pictures(game) {
            Ok(all) => all,
            Err(Problem::LeftOut) => return (Vec::new(), Official::LeftOut),
            Err(_) => return (Vec::new(), Official::NoKey),
        };
        let official = match online.of(game) {
            _ if !all.is_empty() => Official::Here,
            OnlineGame::Several { .. } => Official::Unclear,
            _ => Official::Nothing,
        };
        let tiles = all.into_iter().map(|one| Tile {
            which: Which::Igdb { id: one.id },
            shows: Some(MadeFor::Igdb(one.shows)),
        });
        (tiles.collect(), official)
    }

    /// The file that the owner picked, as long as it is one that SUL can show.
    pub(crate) fn chosen_picture(&self, game_id: &str) -> Option<PathBuf> {
        let file = self.manager().ok()?.artwork_of(game_id).ok()??;
        if pictures::can_be_shown(&file) {
            return Some(file);
        }
        // The folder with everything of SUL can be in another place now, on another drive for example.
        let name = file.file_name()?.to_str()?;
        self.own_pictures.named(game_id, name)
    }

    /// The picture that a game has when the owner chose none.
    fn automatic_picture(&self, game: &GameView) -> Option<(Automatic, Vec<u8>)> {
        let of_steam = || self.steam_pictures()?.of(game.steam_app_id?);
        let of_igdb = || self.online().ok()?.cover(&game.id);
        of_steam()
            .map(|bytes| (Automatic::Steam, bytes))
            .or_else(|| Some((Automatic::Igdb, of_igdb()?)))
    }

    /// One picture for the list to choose from. Without `which` it is the one that the game has when the owner chose none.
    fn small_picture(&self, game: &GameView, which: Option<&Which>) -> Result<Vec<u8>, String> {
        let Some(which) = which else {
            let automatic = self.automatic_picture(game).map(|(_, bytes)| bytes);
            return automatic.ok_or_else(gone);
        };
        match self.file_of(game, which) {
            Some(file) => pictures::read(&file).ok_or_else(gone),
            None => self.fetched(game, which, Size::Small),
        }
    }

    /// Give a game one of the pictures that are offered, or with none the one it has by itself.
    fn use_picture(&self, game: &GameView, which: Option<&Which>) -> Result<(), String> {
        let file = match which {
            None => None,
            Some(which) => Some(self.kept_here(game, which)?),
        };
        let manager = self.manager()?;
        manager
            .set_artwork(&game.id, file.as_deref())
            .map_err(words)
    }

    /// The file of a picture, after SUL made its copy of one that is offered somewhere else.
    fn kept_here(&self, game: &GameView, which: &Which) -> Result<PathBuf, String> {
        let kept = |place, name: &str, bytes: &[u8]| {
            let kept = self.own_pictures.keep(&game.id, place, name, bytes);
            kept.map_err(words)
        };
        let here = self.file_of(game, which);
        // Steam can have another picture under this name tomorrow.
        if let Which::Steam { file } = which {
            let bytes = here.and_then(|file| pictures::read(&file));
            return kept("steam", file, &bytes.ok_or_else(gone)?);
        }
        if let Some(here) = here {
            return Ok(here);
        }
        let bytes = self.fetched(game, which, Size::Large)?;
        match which {
            Which::Igdb { id } => kept("igdb", &format!("{id}.jpg"), &bytes),
            Which::FanArt { id } => {
                let ending = pictures::ending(&bytes).unwrap_or_default();
                kept("steamgriddb", &format!("{id}.{ending}"), &bytes)
            }
            Which::Own { .. } | Which::Steam { .. } | Which::Elsewhere => Err(gone()),
        }
    }

    /// The file of a picture that is on this PC, if it is one of those that are offered for this game.
    fn file_of(&self, game: &GameView, which: &Which) -> Option<PathBuf> {
        match which {
            Which::Own { file } => self.own_pictures.named(&game.id, file),
            Which::Steam { file } => self.steam_pictures()?.named(game.steam_app_id?, file),
            // SUL's copy, when the game had this picture once. What is behind such a number never changes.
            Which::Igdb { .. } | Which::FanArt { .. } => {
                let listed = self.own_pictures.list(&game.id).ok()?.pictures;
                let copy = listed.iter().find(|name| which.is_copied_as(name))?;
                self.own_pictures.named(&game.id, copy)
            }
            // The page saw it already: it is the one that the game has.
            Which::Elsewhere => self.chosen_picture(&game.id),
        }
    }

    fn fetched(&self, game: &GameView, which: &Which, size: Size) -> Result<Vec<u8>, String> {
        let fetched = match which {
            Which::Igdb { id } => self.online()?.picture(game, id, size),
            Which::FanArt { id } => self.online()?.fan_picture(game, *id, size),
            Which::Own { .. } | Which::Steam { .. } | Which::Elsewhere => return Err(gone()),
        };
        fetched.map_err(|problem| problem.to_string())
    }
}

fn gone() -> String {
    "this picture is not there any more".into()
}

/// What is said here also goes into SUL's log. An error of the disk names the file, and that lies in a folder named after the game.
fn words(error: Error) -> String {
    match error {
        Error::Io { source, .. } => {
            format!("SUL cannot get at the pictures of this game: {source}")
        }
        other => told(other),
    }
}

async fn with_game<T: Send + 'static>(
    state: State<'_, AppState>,
    game_id: String,
    work: impl FnOnce(&AppState, GameView) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let app = state.inner().clone();
    blocking(move || work(&app, app.game(&game_id)?)).await
}

/// The pictures that a game can have, and the one it has.
#[tauri::command]
pub async fn pictures_of(
    game_id: String,
    state: State<'_, AppState>,
) -> Result<PicturesView, String> {
    with_game(state, game_id, |app, game| app.pictures_view(&game)).await
}

/// One of these pictures, for the list. Without `which` it is the one that the game has when the owner chose none.
#[tauri::command]
pub async fn picture_small(
    game_id: String,
    which: Option<Which>,
    state: State<'_, AppState>,
) -> Result<Response, String> {
    with_game(state, game_id, move |app, game| {
        app.small_picture(&game, which.as_ref()).map(Response::new)
    })
    .await
}

/// Give a game one of these pictures, or with none the one it has by itself.
#[tauri::command]
pub async fn picture_use(
    game_id: String,
    which: Option<Which>,
    state: State<'_, AppState>,
) -> Result<PicturesView, String> {
    with_game(state, game_id, move |app, game| {
        app.use_picture(&game, which.as_ref())?;
        app.pictures_view(&game)
    })
    .await
}

/// Put a picture into the folder of a game and give it to the game. The body is the picture itself, and the game's id a header: as
/// JSON a large picture would take the page seconds.
#[tauri::command]
pub async fn picture_add(
    request: Request<'_>,
    state: State<'_, AppState>,
) -> Result<PicturesView, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return answer(Err("the picture is missing".into()));
    };
    let (headers, bytes) = (request.headers(), bytes.clone());
    let game_id = headers.get("game-id").and_then(|id| id.to_str().ok());
    let game_id = game_id.unwrap_or_default().to_owned();
    with_game(state, game_id, move |app, game| {
        let file = app.own_pictures.add(&game.id, &bytes).map_err(words)?;
        app.use_picture(&game, Some(&Which::Own { file }))?;
        app.pictures_view(&game)
    })
    .await
}

/// Show the owner the folder where they can put pictures for a game.
#[tauri::command]
pub async fn pictures_open_folder(
    game_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    with_game(state, game_id, |app, game| {
        let folder = app.own_pictures.folder(&game.id).map_err(words)?;
        app.player.show_folder(&folder).map_err(words)
    })
    .await
}
