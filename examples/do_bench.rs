//! Local benchmark of a hosted `Session` loop with JSON serialization
//! (simulating a Cloudflare Durable Object match room).
//!
//! Run: `cargo run --locked --release --features serde --example do_bench`

use sorcery_engine::session::*;
use std::time::Instant;

fn main() {
    let deck = DeckSpec {
        avatar: card_by_name("Ironclad").unwrap(),
        atlas: vec![card_by_name("Steppe").unwrap(); 30],
        spellbook: vec![card_by_name("Sand Worm").unwrap(); 60],
        collection: vec![],
    };
    let matches = 50usize;
    let max_steps = 120usize;
    let mut total_steps = 0usize;
    let mut total_decision_bytes = 0usize;
    let mut total_event_bytes = 0usize;

    let t0 = Instant::now();
    for seed in 0..matches as u32 {
        let mut session = Session::for_study(GameConfig {
            references: [None; 2],
            decks: [deck.clone(), deck.clone()],
            first_player: Player::try_from((seed & 1) as u8).unwrap(),
            seed,
            format: GameFormat::Constructed,
            tournament: Default::default(),
        })
        .unwrap();

        for _ in 0..max_steps {
            let Some(seat) = session.pending_players().next() else {
                break;
            };
            let Some(decision) = session.decision(seat) else {
                break;
            };
            let d_json = serde_json::to_string(&decision).unwrap();
            total_decision_bytes += d_json.len();

            // Pick a legal visible choice (prefer KeepHand / PlaySite / Draw / EndTurn).
            let vis = &decision.observation().visible_choices;
            if vis.is_empty() {
                break;
            }
            let idx = vis
                .iter()
                .position(|a| {
                    matches!(
                        a,
                        Action::KeepHand
                            | Action::AvatarPlaySite { .. }
                            | Action::DrawChoice { .. }
                            | Action::CastMinion { .. }
                            | Action::EndTurn
                    )
                })
                .unwrap_or(0);

            let prev = session.revision();
            session.submit(seat, &decision, Choice::Visible(idx)).unwrap();

            // Project events for both seats + 1 spectator (matching DO broadcast).
            for v in [
                Viewer::from(Player::try_from(0).unwrap()),
                Viewer::from(Player::try_from(1).unwrap()),
                Viewer::spectator(),
            ] {
                let ev_json = serde_json::to_string(&session.events_since(v, prev)).unwrap();
                total_event_bytes += ev_json.len();
            }
            total_steps += 1;
        }
    }
    let dt = t0.elapsed();
    let ms_per_step = (dt.as_secs_f64() * 1000.0) / total_steps as f64;
    let steps_per_match = total_steps as f64 / matches as f64;
    let ms_per_match = ms_per_step * steps_per_match;

    println!("matches:              {matches}");
    println!("total_steps:          {total_steps} ({steps_per_match:.1} steps/match)");
    println!("wall_time:            {dt:.2?}");
    println!("cpu_per_step:         {ms_per_step:.3} ms (native release; ~2-3x in WASM)");
    println!("cpu_per_match:        {ms_per_match:.1} ms (native release)");
    println!(
        "avg_decision_json:    {:.1} KB",
        (total_decision_bytes as f64 / total_steps as f64) / 1024.0
    );
    println!(
        "avg_events_json_x3:   {:.2} KB/step (2 seats + 1 spectator)",
        (total_event_bytes as f64 / total_steps as f64) / 1024.0
    );
}
