//! The command line.

use crate::message::Message;
use enfilade::TurnSearch;
use enfilade_plan::{Point, parse_nano};

pub const USAGE: &str = "\
usage: enfilade EDGES OUT_CSV [--sources A,B,...]
       enfilade plan PLAN_DXF SPACING SEED_X SEED_Y OUT_CSV [--sources A,B,...] [--merge MERGE_LINKS] [--geojson OUT_GEOJSON] [--metric] [--angular | --angular-exact]
       enfilade level LEVEL_JSON OUT_CSV [--seed SEED_X SEED_Y] [--sources A,B,...] [--merge MERGE_LINKS] [--geojson OUT_GEOJSON] [--metric] [--angular | --angular-exact]
       enfilade axial PLAN_DXF SEED_X SEED_Y OUT_CSV [--fewest] [--radius R] [--geojson OUT_GEOJSON]
       enfilade axial-drawn AXIAL_DXF OUT_CSV [--radius R] [--geojson OUT_GEOJSON]";

pub enum Command {
    Edges { input: String, output: String, sources: Option<Vec<usize>> },
    Plan(PlanArgs),
    Level(LevelArgs),
    Axial(AxialArgs),
}

pub struct PlanArgs {
    pub input: String,
    pub spacing: i64,
    pub seed: Point,
    pub map: MapArgs,
}

pub struct LevelArgs {
    pub input: String,
    /// In place of the seed in the file.
    pub seed: Option<Point>,
    pub map: MapArgs,
}

/// The output of a visibility map, and its options.
#[derive(Default)]
pub struct MapArgs {
    pub output: String,
    pub sources: Option<Vec<usize>>,
    /// Files of merge links.
    pub merge_files: Vec<String>,
    pub geojson: Option<String>,
    pub metric: bool,
    pub angular: Option<TurnSearch>,
}

pub struct AxialArgs {
    pub input: String,
    /// None for a hand-drawn map.
    pub seed: Option<Point>,
    pub output: String,
    pub fewest: bool,
    pub radius: u32,
    pub geojson: Option<String>,
}

/// The rest of the arguments.
struct Args<I>(I);

impl<I: Iterator<Item = String>> Args<I> {
    fn next(&mut self) -> Result<String, Message> {
        self.0.next().ok_or_else(|| bad_usage("an argument is missing"))
    }

    /// A number from the argument that the usage calls `name`.
    fn decimal(&mut self, name: &str) -> Result<i64, Message> {
        parse_nano(self.next()?.as_bytes()).ok_or_else(|| Message::new("must be a decimal number in range").at(name))
    }

    fn seed(&mut self) -> Result<Point, Message> {
        let (x, y) = (self.decimal("SEED_X")?, self.decimal("SEED_Y")?);
        Ok(Point::new(x, y).expect("each number is in range"))
    }

    fn sources(&mut self) -> Result<Option<Vec<usize>>, Message> {
        let list = whole_numbers(self.next()?.replace(',', " ").as_bytes());
        let list = list.ok_or_else(|| Message::new("must be whole numbers with commas between them").at("--sources"))?;
        Ok(Some(list.into_iter().map(|v| v as usize).collect()))
    }
}

/// A fault in the form of the command, with all the forms that there are.
fn bad_usage(problem: impl std::fmt::Display) -> Message {
    Message::new(problem).help(USAGE)
}

fn unknown(argument: &str) -> Message {
    bad_usage("is not an argument here").at(argument)
}

pub fn parse(args: impl Iterator<Item = String>) -> Result<Command, Message> {
    let mut args = Args(args);
    let first = args.next()?;
    match first.as_str() {
        "plan" => parse_plan(args).map(Command::Plan),
        "level" => parse_level(args).map(Command::Level),
        "axial" => parse_axial(args, false).map(Command::Axial),
        "axial-drawn" => parse_axial(args, true).map(Command::Axial),
        _ => {
            let output = args.next()?;
            let sources = match args.0.next().as_deref() {
                None => None,
                Some("--sources") => args.sources()?,
                Some(other) => return Err(unknown(other)),
            };
            if let Some(other) = args.0.next() {
                return Err(unknown(&other));
            }
            Ok(Command::Edges { input: first, output, sources })
        }
    }
}

fn parse_plan(mut args: Args<impl Iterator<Item = String>>) -> Result<PlanArgs, Message> {
    let input = args.next()?;
    let spacing = args.decimal("SPACING")?;
    let seed = args.seed()?;
    let mut map = MapArgs { output: args.next()?, ..MapArgs::default() };
    while let Some(flag) = args.0.next() {
        map.option(&flag, &mut args)?;
    }
    Ok(PlanArgs { input, spacing, seed, map })
}

fn parse_level(mut args: Args<impl Iterator<Item = String>>) -> Result<LevelArgs, Message> {
    let input = args.next()?;
    let mut map = MapArgs { output: args.next()?, ..MapArgs::default() };
    let mut seed = None;
    while let Some(flag) = args.0.next() {
        match flag.as_str() {
            "--seed" => seed = Some(args.seed()?),
            _ => map.option(&flag, &mut args)?,
        }
    }
    Ok(LevelArgs { input, seed, map })
}

impl MapArgs {
    fn option(&mut self, flag: &str, args: &mut Args<impl Iterator<Item = String>>) -> Result<(), Message> {
        match flag {
            "--sources" => self.sources = args.sources()?,
            "--merge" => self.merge_files.push(args.next()?),
            "--geojson" => self.geojson = Some(args.next()?),
            "--metric" => self.metric = true,
            "--angular" => self.angular = Some(TurnSearch::BestArrival),
            "--angular-exact" => self.angular = Some(TurnSearch::Exact),
            _ => return Err(unknown(flag)),
        }
        Ok(())
    }
}

fn parse_axial(mut args: Args<impl Iterator<Item = String>>, drawn: bool) -> Result<AxialArgs, Message> {
    let input = args.next()?;
    let seed = if drawn { None } else { Some(args.seed()?) };
    let mut axial = AxialArgs { input, seed, output: args.next()?, fewest: false, radius: 3, geojson: None };
    while let Some(flag) = args.0.next() {
        match flag.as_str() {
            "--fewest" if !drawn => axial.fewest = true,
            "--radius" => match whole_numbers(args.next()?.as_bytes()).as_deref() {
                Some(&[radius]) => axial.radius = radius,
                _ => return Err(Message::new("must be a whole number").at("--radius")),
            },
            "--geojson" => axial.geojson = Some(args.next()?),
            _ => return Err(unknown(&flag)),
        }
    }
    Ok(axial)
}

/// Decimal numbers below 2^32 − 1 with white space between them. None if there is anything else.
pub fn whole_numbers(text: &[u8]) -> Option<Vec<u32>> {
    let number = |word: &[u8]| {
        let digits = word.iter().all(u8::is_ascii_digit).then_some(word)?;
        std::str::from_utf8(digits).ok()?.parse().ok().filter(|&value| value < u32::MAX)
    };
    text.split(|b| matches!(b, b' ' | b'\n' | b'\r' | b'\t')).filter(|word| !word.is_empty()).map(number).collect()
}
