//! The commands about looking games up on the internet. What they do, and what they never do, is in `sul_net`.

use sul_launcher::hours::Clock;
use sul_launcher::service::GameView;
use sul_net::{Cards, FanArt, GameNews, Hidden, Hit, Online, OnlineGame, OnlineView, Problem};
use tauri::State;
use tauri::ipc::Response;

use crate::commands::{AppState, blocking};

async fn ask<T: Send + 'static>(
    state: State<'_, AppState>,
    work: impl FnOnce(&Online) -> Result<T, Problem> + Send + 'static,
) -> Result<T, String> {
    let app = state.inner().clone();
    blocking(move || work(app.online()?).map_err(words)).await
}

async fn ask_about<T: Send + 'static>(
    state: State<'_, AppState>,
    game_id: String,
    work: impl FnOnce(&Online, &GameView) -> Result<T, Problem> + Send + 'static,
) -> Result<T, String> {
    let app = state.inner().clone();
    blocking(move || {
        let game = app.game(&game_id)?;
        work(app.online()?, &game).map_err(words)
    })
    .await
}

/// Change something, and say how things stand then.
async fn change(
    state: State<'_, AppState>,
    work: impl FnOnce(&AppState, &Online) -> Result<(), String> + Send + 'static,
) -> Result<OnlineView, String> {
    let app = state.inner().clone();
    blocking(move || {
        let online = app.online()?;
        work(&app, online)?;
        Ok(online.view())
    })
    .await
}

fn words(problem: Problem) -> String {
    problem.to_string()
}

/// Whether SUL has a key, how many games it found, and what it is doing.
#[tauri::command]
pub async fn online_view(state: State<'_, AppState>) -> Result<OnlineView, String> {
    ask(state, |online| Ok(online.view())).await
}

/// Keep the owner's key for IGDB, if Twitch takes it, and look all games up with it. `proof` is its secret half: it goes to Twitch and
/// into Windows' safe place for keys, and never back to the page.
#[tauri::command]
pub async fn online_save_key(
    id: String,
    proof: String,
    state: State<'_, AppState>,
) -> Result<OnlineView, String> {
    let proof = Hidden::new(proof);
    change(state, move |app, online| {
        online.save_key(&id, proof.expose()).map_err(words)?;
        app.look_up(false)
    })
    .await
}

/// Remove the key, and with `forget` also everything SUL found with it.
#[tauri::command]
pub async fn online_remove_key(
    forget: bool,
    state: State<'_, AppState>,
) -> Result<OnlineView, String> {
    change(state, move |_, online| {
        online.remove_key(forget).map_err(words)
    })
    .await
}

/// Whether games for adults are looked up, too.
#[tauri::command]
pub async fn online_adult_too(too: bool, state: State<'_, AppState>) -> Result<OnlineView, String> {
    change(state, move |app, online| {
        online.adult_too(too, &app.games()?).map_err(words)?;
        app.look_up(false)
    })
    .await
}

/// Look the games up that SUL does not know yet, or with `again` all of them. Without a key nothing happens.
#[tauri::command]
pub async fn online_look_up(again: bool, state: State<'_, AppState>) -> Result<OnlineView, String> {
    change(state, move |app, _| app.look_up(again)).await
}

#[tauri::command]
pub async fn online_stop(state: State<'_, AppState>) -> Result<OnlineView, String> {
    change(state, |_, online| {
        online.stop();
        Ok(())
    })
    .await
}

/// What SUL knows about one game from the internet. This asks only what it wrote down.
#[tauri::command]
pub async fn online_of(game_id: String, state: State<'_, AppState>) -> Result<OnlineGame, String> {
    ask_about(state, game_id, |online, game| Ok(online.of(game))).await
}

/// The games that IGDB finds for a name that the owner typed.
#[tauri::command]
pub async fn online_search(name: String, state: State<'_, AppState>) -> Result<Vec<Hit>, String> {
    ask(state, move |online| online.search(&name)).await
}

/// The cover of a game that IGDB found, small.
#[tauri::command]
pub async fn online_small_cover(
    cover: String,
    state: State<'_, AppState>,
) -> Result<Response, String> {
    ask(state, move |online| {
        online.small_cover(&cover).map(Response::new)
    })
    .await
}

/// The owner says which game on IGDB it is, or with none that it is not there.
#[tauri::command]
pub async fn online_choose(
    game_id: String,
    igdb_id: Option<u64>,
    state: State<'_, AppState>,
) -> Result<OnlineGame, String> {
    let app = state.inner().clone();
    blocking(move || {
        let game = app.game(&game_id)?;
        let now = Clock::here().unix;
        let chosen = app.online()?.choose(&app, &game, igdb_id, now);
        chosen.map_err(words)
    })
    .await
}

/// What the cards of the games show: what kind of game each is, and which ones the owner has to choose for.
#[tauri::command]
pub async fn online_cards(state: State<'_, AppState>) -> Result<Cards, String> {
    ask(state, |online| Ok(online.cards())).await
}

/// Keep the owner's key for SteamGridDB, if it takes it. The key goes there and into Windows' safe place for keys, and never back to
/// the page.
#[tauri::command]
pub async fn fan_art_save_key(
    key: String,
    state: State<'_, AppState>,
) -> Result<OnlineView, String> {
    let key = Hidden::new(key);
    change(state, move |_, online| {
        online.save_fan_key(key.expose()).map_err(words)
    })
    .await
}

/// Remove this key, and forget which games on SteamGridDB the owner chose.
#[tauri::command]
pub async fn fan_art_remove_key(state: State<'_, AppState>) -> Result<OnlineView, String> {
    change(state, |_, online| online.remove_fan_key().map_err(words)).await
}

/// The fan art that SteamGridDB has for a game: the first pictures, or `more` of them than were offered until now.
#[tauri::command]
pub async fn fan_art_of(
    game_id: String,
    more: bool,
    state: State<'_, AppState>,
) -> Result<FanArt, String> {
    let fan_art = move |online: &Online, game: &GameView| online.fan_art(game, more);
    ask_about(state, game_id, fan_art).await
}

/// The games that SteamGridDB finds for a name that the owner typed.
#[tauri::command]
pub async fn fan_art_search(name: String, state: State<'_, AppState>) -> Result<Vec<Hit>, String> {
    ask(state, move |online| online.fan_games(&name)).await
}

/// The owner says which game on SteamGridDB it is, or with none that SUL is to find it by itself. Gives its fan art.
#[tauri::command]
pub async fn fan_art_choose(
    game_id: String,
    fan_id: Option<u64>,
    state: State<'_, AppState>,
) -> Result<FanArt, String> {
    let choose = move |online: &Online, game: &GameView| online.choose_fan_game(game, fan_id);
    ask_about(state, game_id, choose).await
}

/// What the makers of a game write about its updates on Steam. SUL asks there only when the page does, and the page does when the owner
/// opens the version history of the game. With `until` come the posts that are not newer than that.
#[tauri::command]
pub async fn online_news(
    game_id: String,
    until: Option<u64>,
    state: State<'_, AppState>,
) -> Result<GameNews, String> {
    let news = move |online: &Online, game: &GameView| online.news(game, until);
    ask_about(state, game_id, news).await
}
