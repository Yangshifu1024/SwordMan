//! One isolated training instance per connection. Only the clock steps it.
use game_core::{Actions, CharacterId, TICK_HZ, TrainingPose};
use protocol::{Binding, ErrorCode, Intent, Pose, Reply, VERSION};

pub struct Session {
    binding: Binding,
    tick: u32,
    input: Actions,
    last_input: u32,
    pose: TrainingPose,
}

impl Session {
    pub fn new(epoch: u32) -> Self {
        Self {
            binding: Binding {
                actor: CharacterId(epoch.into()),
                epoch,
                accepted: 0,
            },
            tick: 0,
            input: Actions::default(),
            last_input: 0,
            pose: TrainingPose::default(),
        }
    }

    pub fn restore(epoch: u32, actor: u64, x: i32, z: i32) -> Self {
        let mut session = Self::new(epoch);
        session.binding.actor = CharacterId(actor);
        session.pose = TrainingPose::restore(x, z);
        session
    }

    fn instance(&self) -> String {
        format!("training-{}-{}", self.binding.actor.0, self.binding.epoch)
    }

    pub fn welcome(&self) -> Reply {
        Reply::Welcome {
            version: VERSION,
            epoch: self.binding.epoch,
            actor: self.binding.actor.0.to_string(),
            instance: self.instance(),
            tick_hz: TICK_HZ,
        }
    }

    pub fn submit(&mut self, intent: Intent) -> Result<(), ErrorCode> {
        // Only replaceable movement is supported. Never acknowledge an
        // unimplemented action as if it had been executed.
        if intent.jump
            || intent.medicine
            || intent.travel.is_some()
            || intent.held | intent.pressed != 0
        {
            return Err(ErrorCode::Unsupported);
        }
        let command = self
            .binding
            .accept(intent)
            .ok_or(ErrorCode::InvalidIntent)?;
        self.input = command.actions;
        self.last_input = self.tick;
        Ok(())
    }

    pub fn step(&mut self) -> Option<Reply> {
        if self.tick - self.last_input >= TICK_HZ / 4 {
            self.input = Actions::default();
        }
        self.tick += 1;
        self.pose.step(self.tick, self.input);
        self.tick
            .is_multiple_of(TICK_HZ / 20)
            .then(|| Reply::Snapshot {
                epoch: self.binding.epoch,
                tick: self.tick,
                ack: self.binding.accepted,
                instance: self.instance(),
                actors: vec![Pose {
                    actor: self.binding.actor.0.to_string(),
                    millimetres: self.pose.millimetres(),
                    life: 100,
                    action: u16::from(self.pose.running),
                    started: self.pose.started,
                    facing_mrad: self.pose.facing_mrad,
                }],
            })
    }
}

#[test]
fn input_bursts_do_not_advance_the_clock_and_silence_stops_motion() {
    let mut session = Session::new(1);
    for sequence in 1..=100 {
        session
            .submit(Intent {
                version: VERSION,
                epoch: 1,
                sequence,
                axis: [1, 0],
                pressed: 0,
                held: 0,
                jump: false,
                medicine: false,
                travel: None,
            })
            .unwrap();
    }
    assert_eq!(session.pose.millimetres(), [0; 3]);
    let frames: Vec<_> = (0..TICK_HZ).filter_map(|_| session.step()).collect();
    assert_eq!(frames.len(), 20);
    assert_eq!(session.pose.millimetres(), [1350, 0, 0]);
    assert!(!session.pose.running);
}
