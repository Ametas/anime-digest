//! Словарь команд на английском. Запись образцов — [`crate::marks`].

use anime_core::diary::Status::{Completed, Dropped, OnHold, Planned, Watching};

use crate::{
    Reason,
    marks::{
        Mark::{
            Add, Clear, Delete, FromDiary, Hard, More, Negation, RatingNoun, Refuse, Restore, Seen,
            Series, Set, Soft, Verb,
        },
        Rule::{
            Count, Delta, Fixed, Loose, Part, Progress, Rating, RatingOf, Season, SetRating, Year,
        },
        Words,
    },
};

pub const WORDS: Words = Words {
    classes: &[
        ("episodes", "episode|episodes|ep|eps"),
        ("chapters", "chapter|chapters|volume|volumes"),
        ("season", "season|seasons"),
        ("part", "part|parts|cour"),
        ("points", "point|points|star|stars"),
        ("rating", "rating|score|grade"),
        ("list", "plan|plans|planned|watchlist"),
    ],
    units: &["episodes", "chapters", "season", "part", "points"],
    patterns: &[
        // прибавить и убавить
        ("#c more @episodes?", Delta(1)),
        ("another #c @episodes?", Delta(1)),
        ("another|next|new @episodes", Fixed(&[More, Series])),
        ("the next|new @episodes", Fixed(&[More, Series])),
        ("plus|+ #c @episodes?", Delta(1)),
        ("plus an|a? @episodes", Fixed(&[More, Series])),
        ("minus|- #c @episodes?", Delta(-1)),
        ("minus an|a? @episodes", Fixed(&[Clear, Series])),
        ("#c @episodes? back|fewer|less", Delta(-1)),
        // номер серии и количество
        (
            "up? to|on|at|until|till|through the? @episodes number? #",
            Progress,
        ),
        (
            "up? to|on|at|until|till|through the? #o @episodes?",
            Progress,
        ),
        ("up to #c @episodes?", Progress),
        ("the? #o @episodes", Progress),
        ("@episodes number? #", Progress),
        ("the? first #c @episodes", Progress),
        ("only #c @episodes?", Progress),
        ("#c in total", Progress),
        ("#c out? of #c @episodes", Progress),
        ("#c @episodes", Count),
        ("on|at #c", Loose),
        ("an|a|the? @episodes", Fixed(&[Series])),
        // до конца
        ("the? last|final @episodes", Fixed(&[Hard(Completed)])),
        (
            "all|every of? the? #c? @episodes",
            Fixed(&[Hard(Completed)]),
        ),
        ("to|till|until the end", Fixed(&[Hard(Completed)])),
        ("completely", Fixed(&[Hard(Completed)])),
        // сезон, часть, год
        ("of|in|from? @season number? #", Season),
        ("of|in|from? the? #o @season", Season),
        ("#c @season", Fixed(&[Refuse(Reason::Unknown)])),
        ("of|in|from? @part number? #", Part),
        ("of|in|from? the? #o @part", Part),
        ("from|of #c", Year),
        // оценка
        ("a? #c out? of ten|10", Rating),
        ("#c @points", Rating),
        ("a|the? @rating of|is|to? #c", RatingOf),
        ("the|my? @rating of|for|from?", Fixed(&[RatingNoun])),
        (
            "rate|rated|give|gave|scored|set it|this|that? a|an|at|to? #c",
            SetRating,
        ),
        ("rate|rated|give|gave|scored|set", Fixed(&[Set])),
        // статусы
        (
            "plan|planning|want|going to watch|see|start",
            Fixed(&[Hard(Planned)]),
        ),
        ("wanna watch|see", Fixed(&[Hard(Planned)])),
        (
            "back? to|in|on|into|as my|the? @list list?",
            Fixed(&[Hard(Planned)]),
        ),
        ("watch later", Fixed(&[Hard(Planned)])),
        (
            "started|start|began|begin watching?",
            Fixed(&[Soft(Watching)]),
        ),
        ("currently? watching", Fixed(&[Soft(Watching)])),
        ("back? to|as watching", Fixed(&[Hard(Watching)])),
        ("on hold|pause", Fixed(&[Hard(OnHold)])),
        ("paused|pause", Fixed(&[Hard(OnHold)])),
        (
            "to|as? dropped|drop|dropping|abandoned|abandon",
            Fixed(&[Hard(Dropped)]),
        ),
        ("gave up on?", Fixed(&[Hard(Dropped)])),
        ("stopped|quit watching", Fixed(&[Hard(Dropped)])),
        (
            "finished|finish|completed|complete|done watching|with?",
            Fixed(&[Soft(Completed)]),
        ),
        ("watched", Fixed(&[Soft(Completed)])),
        (
            "to|as completed|finished|watched|complete",
            Fixed(&[Hard(Completed)]),
        ),
        ("saw|seen|watch", Fixed(&[Seen])),
        // строка, удаление, служебные глаголы
        ("clear|remove|erase|reset|unset", Fixed(&[Clear])),
        ("delete", Fixed(&[Delete])),
        ("restore|return", Fixed(&[Restore])),
        ("bring|put back", Fixed(&[Restore])),
        (
            "from my|the? diary|list|plan|plans|watchlist",
            Fixed(&[FromDiary]),
        ),
        ("add", Fixed(&[Add])),
        ("put|move|mark", Fixed(&[Verb])),
        ("to my|the? diary|list", Fixed(&[Verb])),
        // не поддерживаем
        ("# more? @chapters", Fixed(&[Refuse(Reason::Manga)])),
        ("@chapters #", Fixed(&[Refuse(Reason::Manga)])),
        ("read|reading", Fixed(&[Refuse(Reason::Manga)])),
        ("everything", Fixed(&[Refuse(Reason::Bulk)])),
        (
            "all of? my|the|anime|titles|shows",
            Fixed(&[Refuse(Reason::Bulk)]),
        ),
        (
            "add|write|make|take|leave|save|create a|the|my? note|notes|comment",
            Fixed(&[Refuse(Reason::Note)]),
        ),
        (
            "rewatching|rewatched|rewatch|again",
            Fixed(&[Refuse(Reason::Unknown)]),
        ),
        // отрицание
        (
            "not|never|haven't|don't|didn't yet|want|going|change|touch",
            Fixed(&[Negation]),
        ),
    ],
    not: &[
        "not", "don't", "dont", "didn't", "didnt", "haven't", "havent", "hasn't", "never", "won't",
        "can't", "couldn't", "isn't",
    ],
    links: &["and", "then", "but"],
    all: &["all"],
    filler: &[
        "please",
        "yesterday",
        "today",
        "already",
        "finally",
        "just",
        "now",
        "also",
        "too",
    ],
    pronouns: &[
        "i", "i'm", "i've", "i'd", "i'll", "we", "am", "have", "did", "do", "it", "its", "it's",
        "this", "that", "the", "a", "an", "to", "of", "for", "on", "me", "my",
    ],
    first_person: &["i", "i'm", "i've", "i'd", "i'll", "we"],
    of: &["of", "for", "from", "in", "to"],
    kind: &["anime"],
    cancel: &["cancel", "never mind", "nevermind", "stop", "forget it"],
    save: &["save", "save it", "record", "record it"],
    no: &["no", "nope"],
};
