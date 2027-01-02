// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What each diagnostic code means, for `stationowl explain`.

#[derive(Debug)]
pub struct Code {
    pub code: &'static str,
    pub title: &'static str,
    /// Why it is reported and how to fix it.
    pub text: &'static str,
}

/// The explanation of a code; letter case does not matter.
pub fn explain(code: &str) -> Option<&'static Code> {
    CODES.iter().find(|c| c.code.eq_ignore_ascii_case(code))
}

const fn code(code: &'static str, title: &'static str, text: &'static str) -> Code {
    Code { code, title, text }
}

/// P0xxx: how it is written. P1xxx: what a plant says. P2xxx: what a scenario says. P3xxx: what a
/// requirement says. R1xxx: what a review finds.
pub const CODES: &[Code] = &[
    code(
        "P0001",
        "a character that has no meaning here",
        "Names use English letters, digits and _. Put other text in quotes, write decimals with a\n\
         point (0.5) and put a space between a number and its unit (120 bar).",
    ),
    code(
        "P0002",
        "tab in the indentation",
        "Indentation shows what belongs to a unit, and a tab has no fixed width. Use spaces.",
    ),
    code(
        "P0003",
        "indentation matches no line above",
        "Lines that belong to the same unit start in the same column. Move the line to the column\n\
         of its neighbours.",
    ),
    code(
        "P0004",
        "unknown statement",
        "A line starts with a statement word (plant, unit, node, connect, measure, state, alarm,\n\
         service, source, template, use, set) or an equipment kind (tank, pump, valve, …).",
    ),
    code(
        "P0005",
        "something else was expected",
        "The message names what is missing at this place. docs/LANGUAGE.md shows every statement.",
    ),
    code(
        "P0006",
        "statement in the wrong place",
        "Equipment, nodes, measures and states belong inside a unit or template; plant and template\n\
         stand at the top. Below 'use' stands what could stand in the template.",
    ),
    code(
        "P0007",
        "text is not closed",
        "A text starts and ends with \" on the same line.",
    ),
    code(
        "P0008",
        "a value is missing",
        "A property is a lower-case word and a value: volume 800 l. A state has at least two values:\n\
         values stopped, running.",
    ),
    code(
        "P0009",
        "unexpected words",
        "The line was complete, or this clause does not exist for the statement. Lists need commas:\n\
         pump P1, P2.",
    ),
    code(
        "P0010",
        "word from a closed list",
        "Quantities, units, media, priorities, register areas and value types are fixed lists; the\n\
         hint shows the closest word or the whole list.",
    ),
    code(
        "P0011",
        "bad range",
        "A name range counts up in the last number of one name: A1..A4. A number range has its lower\n\
         end first: 0..200 bar.",
    ),
    code(
        "P0012",
        "names and owners do not pair up",
        "Give one owner for all names (measure level L1, L2 on T1) or one for each\n\
         (measure hours H1, H2 on P1, P2).",
    ),
    code(
        "P0013",
        "written twice",
        "A clause, label or state value may appear once on a line. Delete one of them.",
    ),
    code(
        "P0014",
        "number out of range",
        "Stations, addresses, bits and counts are whole numbers with fixed bounds; a delay is not\n\
         negative.",
    ),
    code(
        "P0016",
        "this statement has no lines of its own",
        "Only unit, template, use and source are followed by indented lines. Start the line in the\n\
         column of the line above.",
    ),
    code(
        "P0017",
        "place that a command cannot write",
        "A device takes commands in coils and holding registers over Modbus; input registers and discrete inputs\n\
         are only read. One bit of a register cannot be written without the others beside it.",
    ),
    code(
        "P0018",
        "not one topic",
        "A value has one topic, without + or #, and at most one field, value.bar for {\"value\":\n\
         {\"bar\": 1}}. In a template {unit} is the name of the unit of the value, {tag} its own\n\
         name and {number} the digits at the end of the unit's name: INV07 is 7.",
    ),
    code(
        "P0019",
        "not the name of a photo",
        "The photo of an equipment is a file in the folder 'photos' beside the plant, and only its\n\
         name is written: photo \"p1.jpg\", without a way to it. Letters without accents, digits, '.',\n\
         '-' and '_', and the ending png, jpg, jpeg or webp. Telephones often write HEIC: export it.",
    ),
    code(
        "P0020",
        "no power factor",
        "The power factor of an equipment is what it takes or gives at work: real by apparent power,\n\
         above 0 and at most 1. A plate that says 'cos phi 0.86' is power-factor 0.86.",
    ),
    code(
        "P1001",
        "unknown name",
        "The name is not declared in this unit, in a unit around it or in the plant. Check the\n\
         spelling, write the path from another unit (HPU/PT1), or declare it: a junction needs a\n\
         node line. A 'set' line only sees what is below its own unit.",
    ),
    code(
        "P1002",
        "name already used",
        "Everything in one unit shares its names: units, nodes, equipment, measures and states.\n\
         Rename one. Two alarms on one value in the same direction need a name: name low_low.",
    ),
    code(
        "P1003",
        "the name is something else",
        "Connections join equipment and nodes; measures belong to equipment, nodes or units; alarms\n\
         and source rows take measures and states; a report is of units and has the values of measures.",
    ),
    code(
        "P1004",
        "the limit does not fit the value",
        "A measure is compared with a number, a state with one of its values by == or !=.",
    ),
    code(
        "P1005",
        "connected to itself",
        "A connection needs two different ends. Check from and to.",
    ),
    code(
        "P1006",
        "nothing connects to this",
        "Equipment without a connection has no place in the process screen. Add from, to or on, or a\n\
         connect line; delete the element if it is a leftover. A fan that blows out of a room is a\n\
         motor 'to' a node, such as node duct \"Exhaust air\".",
    ),
    code(
        "P1007",
        "unit does not fit the quantity",
        "Each quantity has its own units, for example pressure in bar. Use one from the hint.",
    ),
    code(
        "P1008",
        "limit in another unit than its measure",
        "Numbers are never converted. Write the limit and the deadband in the unit of the measure, or\n\
         leave the unit out.",
    ),
    code(
        "P1009",
        "limit outside the measure's range",
        "Such an alarm is either always active or never. Correct the limit or widen the range.",
    ),
    code(
        "P1010",
        "value without a source",
        "Other values of the plant are read from a device but this one is not, so it would stay\n\
         empty. Add a source row for it.",
    ),
    code(
        "P1011",
        "two things on one address",
        "Two values would always show the same number, two commands would do the same. Correct one address; types of 32\n\
         bits take two registers, those of 64 bits four. Instances of a template need a step: step station 1 or step address 100.",
    ),
    code(
        "P1012",
        "value with two sources",
        "A value is read from one place. Delete one of the source rows.",
    ),
    code(
        "P1013",
        "address does not exist",
        "After the offset and step of a template, the station is above 255 or the address above\n\
         65535. Use a smaller step, or 'use … device \"…\"' for the later instances.",
    ),
    code(
        "P1014",
        "template contains itself",
        "A template cannot be used inside itself, directly or through another template.",
    ),
    code(
        "P1015",
        "template is never used",
        "Its lines are not checked. Add a use line or delete the template.",
    ),
    code(
        "P1016",
        "this cannot be set here",
        "'set' changes what the template already says: a property of equipment, the range of a\n\
         measure, and the limit, priority, delay and deadband of an alarm (set PT1/low limit 110 bar).",
    ),
    code(
        "P1017",
        "incomplete automatic control",
        "'control' names a measure and needs two different numbers: control PT1 start 130 bar\n\
         stop 160 bar. With start below stop the pump fills, with start above stop it empties or\n\
         cools.",
    ),
    code(
        "P1018",
        "range does not fit the registers",
        "The device cannot send the whole range with this type, scale and offset, so the value would\n\
         stop at the limit. Check the device's register list: often the scale is missing, or the\n\
         value is signed (i16) or takes two registers (u32).",
    ),
    code(
        "P1019",
        "translated in two ways",
        "A translation belongs to the text, not to the place: \"Main pump\" tr \"Ana pompa\" is written\n\
         once and holds for every \"Main pump\". Delete one, or give the two things different texts.",
    ),
    code(
        "P1020",
        "no such rule",
        "'allow' takes a code of 'stationowl review', such as R1004, and the reason in quotes. It holds\n\
         for the unit it stands in, for the whole plant at the top, or for what follows 'on'.",
    ),
    code(
        "P1021",
        "command that does not fit",
        "Pumps, motors, generators and inverters take start, stop and reset, valves open and close,\n\
         breakers open, close and reset. Other equipment is not commanded.",
    ),
    code(
        "P1022",
        "command without a visible effect",
        "After a command its state is looked at: start needs a state with running or on, stop with\n\
         stopped or off, open and close with open and closed, reset with fault and something else. A\n\
         register that the command itself writes shows only what was wanted, not what the machine does.",
    ),
    code(
        "P1023",
        "condition without a command",
        "The condition holds nothing back, because the plant has no such command. Write the command,\n\
         or delete the condition.",
    ),
    code(
        "P1024",
        "no single device to replace",
        "'use … device' puts another device in place of the one that the template names. The template\n\
         must have a source or commands, and all of them on the same device.",
    ),
    code(
        "P1025",
        "nothing to put into the topic",
        "{number} is made of the digits at the end of the unit's name: INV07 is 7. The unit of this\n\
         value has none; name it with a number or write {unit}.",
    ),
    code(
        "P1026",
        "password in the plant",
        "The text of a plant is copied, compared and kept with every revision, so it holds no\n\
         secrets. The address of a broker is host:port.",
    ),
    code(
        "P1027",
        "a broker with and without TLS",
        "All values of one broker come over one connection, and it is either encrypted or not. What\n\
         listens on the port decides: 8883 is mostly TLS, 1883 is not.",
    ),
    code(
        "P1028",
        "two shifts or two tariffs at one time",
        "Energy of a quarter of an hour belongs to one shift and to one tariff. A period past midnight,\n\
         22:00..06:00, goes on in the morning after each of its days.",
    ),
    code(
        "P1029",
        "shifts without a local time",
        "06:00 means nothing without the place. Write the time there in winter, time utc +01:00, and\n\
         'summer eu' behind it where the clock is changed as in the EU.",
    ),
    code(
        "P1030",
        "hours without a tariff",
        "What is used then would stand in the report without a tariff. Cover the whole week; of shifts\n\
         this is not asked, for nobody may be working.",
    ),
    code(
        "P1031",
        "nothing counts for this service",
        "Hours come from a measure of hours on the equipment, or from a state that has 'running' or 'on';\n\
         starts from such a state, closings from one that has 'closed'. What does not run by itself, such\n\
         as a filter, names what does: every 4000 h of P1. Days, weeks, months and years need nothing.",
    ),
    code(
        "P1032",
        "more than one counts for this service",
        "Two counters of hours, or two states that could tell it, may differ. Name the one that counts:\n\
         every 2000 h of H1.",
    ),
    code(
        "P2001",
        "name is not in the plant",
        "A scenario writes full ids from the plant, HPU/P1 and not P1. 'stationowl tags <path>' lists\n\
         the measures and states.",
    ),
    code(
        "P2002",
        "this cannot be done to it",
        "start and stop are for pumps, motors, generators and inverters; open and close for valves\n\
         and breakers; trip and reset for all of them but valves, and for filters; set, release,\n\
         expect and reach take measures and states.",
    ),
    code(
        "P2003",
        "the value does not fit the tag",
        "A measure takes a number in its own unit, a state one of its values. States are compared\n\
         with == or !=.",
    ),
    code(
        "P2004",
        "time after the end, or a window that runs backwards",
        "'run' says how long the scenario takes; nothing can happen after it. A window goes from the\n\
         earlier to the later time.",
    ),
    code(
        "P2005",
        "expectation not met",
        "The simulated plant behaved differently. Run the scenario with --tags and --every to see the\n\
         values around that time; then correct the plant or the expectation. A level that never\n\
         moves has nothing that fills the tank: water comes in from a pump without 'from', or from a\n\
         tank with a pressure through a valve.",
    ),
    code(
        "P2006",
        "tripped before it ever ran",
        "A pump that nothing has needed yet changes nothing when it fails, so what follows may be met without\n\
         a test. Trip it later, or start it before. For a standby pump it may be meant so.",
    ),
    code(
        "P3001",
        "requirement written twice",
        "The id of a requirement goes into reports and other documents, so it stands for one thing.",
    ),
    code(
        "P3002",
        "requirement that checks nothing",
        "Below a requirement stand the lines that decide whether it is met: alarm HPU/PT1 < 100 bar,\n\
         screen HPU shows HPU/PT1, condition HPU/P1 start needs HPU/LT1 > 10 %, or the lines of a scenario with expect, reach or raise.",
    ),
    code(
        "R1001",
        "crowded screen",
        "More than 40 values on one screen are hard to take in at a glance. Divide the unit, or give a\n\
         unit inside it a screen of its own: screen own.",
    ),
    code(
        "R1002",
        "equipment without a label",
        "On screens and in alarms a label says what P1 is. Write it after the name in quotes.",
    ),
    code(
        "R1003",
        "measure without a range",
        "The range gives the bar in a faceplate and the scale of a trend, and lets 'check' find limits\n\
         that can never be reached.",
    ),
    code(
        "R1004",
        "nobody is told",
        "Pressures, temperatures and levels usually have a limit that somebody should hear about. Add an\n\
         alarm, or write that it is meant: allow R1004 on PT2 \"only for diagnosis\".",
    ),
    code(
        "R1005",
        "texts without a translation",
        "The plant has texts in this language, but not all of them; the page then mixes languages. A\n\
         language that only templates bring does not count.",
    ),
    code(
        "R1006",
        "alarm that may chatter",
        "A noisy value at the limit raises an alarm many times in a minute. A deadband (deadband 2 bar)\n\
         or a delay (delay 5 s) keeps it to one.",
    ),
    code(
        "R1007",
        "limit at the end of the range",
        "The transmitter ends there, so the value may never pass the limit. Move the limit inside the\n\
         range or extend the range.",
    ),
    code(
        "R1008",
        "two alarms with one text",
        "Who reads the list cannot tell them apart. Say in the text which of the two it is.",
    ),
    code(
        "R1009",
        "permission that is not used",
        "An 'allow' line without a finding hides the next real one. Delete it.",
    ),
    code(
        "R1010",
        "too many important alarms",
        "Priorities help only when few alarms are urgent. The limits here are at most one fifth urgent\n\
         and two thirds urgent or high, from ten alarms on.",
    ),
    code(
        "R1011",
        "property without an effect",
        "Any word with a value is kept as information, but the simulator knows only some for each kind\n\
         of equipment. Correct the word, or allow R1011 on the equipment if it is for the reader.",
    ),
    code(
        "R1012",
        "stopping can be held back",
        "A condition on stop, or on opening a breaker, keeps a person from switching something off when\n\
         they want to. Usually only switching on needs conditions; where stopping is the danger, allow\n\
         R1012 on the equipment and say why.",
    ),
    code(
        "R1013",
        "range ends below the power that can flow",
        "The rated power of the equipment, or of all sources whose only way out leads through a meter,\n\
         is more than the range of the measure. The value would stop at the end of its range. Write a\n\
         wider range and look whether the device can send it (P1018), or allow R1013 on the measure if\n\
         something else keeps the power down.",
    ),
    code(
        "R1014",
        "photo that cannot be shown",
        "The page would say so in place of the photo; everything else works. The file has to be in the\n\
         folder 'photos' beside the plant, not behind a link to elsewhere, a PNG, JPEG or WebP by its\n\
         content whatever its name says, and at most 2 MB.",
    ),
];
