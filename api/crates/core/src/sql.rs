//! SQL-фрагменты общих правил: видимость каталога, разметка тегов, головы франшиз, тихие часы, отслеживаемые тайтлы. Макросы, а не const,
//! чтобы SQL оставался литералом (sqlx 0.9 не принимает динамические строки). Единственное место каждого правила; в приложении они доступны
//! по имени (`visible!("t")`) через `#[macro_use] extern crate anime_core`.

/// SQL-предикат «тайтл видим пользователю» (псевдоним таблицы `catalog.titles` — аргумент). Единственное место правила 18+/скрытых:
/// подставляется во ВСЕ запросы каталога, дневника, статистики и импорта (см. `catalog::visibility`). Тайтл без деталей
/// (`synced_at is null`) не виден, пока воркер не проверил его возрастной рейтинг и жанры.
///
/// **Только аниме.** Манга лежит в той же таблице (`docs/manga/README.md`), и без этого условия попала бы в поиск, подбор, статистику и канал.
/// Поэтому по умолчанию её не видит никто, а выборка, которой манга нужна, просит об этом явно.
#[macro_export]
macro_rules! visible {
    ($t:literal) => {
        concat!(
            "(",
            $t,
            ".media_type = 'anime' and ",
            $crate::visible_any!($t),
            ")"
        )
    };
}

/// То же без условия «только аниме»: для действий и чтения по конкретному тайтлу, который человек выбрал сам, и для разделов манги
/// (там рядом стоит условие на `media_type`). В списках, подборе и статистике аниме — только `visible!`.
#[macro_export]
macro_rules! visible_any {
    ($t:literal) => {
        concat!(
            "(not ",
            $t,
            ".is_adult and not ",
            $t,
            ".is_hidden and ",
            $t,
            ".synced_at is not null)"
        )
    };
}

/// Видимые тайтлы вида из параметра запроса (`$N` — `anime` или `manga`): списки и поиск, где человек сам выбирает раздел.
#[macro_export]
macro_rules! visible_media {
    ($t:literal, $media:literal) => {
        concat!(
            "(",
            $t,
            ".media_type = ",
            $media,
            " and ",
            $crate::visible_any!($t),
            ")"
        )
    };
}

/// SQL-условие «тайтл размечен боевым прогоном словаря этой версии без ошибки» (псевдоним `catalog.titles` и номер параметра версии — аргументы; третий
/// необязательный аргумент — дополнительное условие над прогоном `r`).
#[macro_export]
macro_rules! tagged_in {
    ($t:literal, $v:literal) => {
        $crate::tagged_in!($t, $v, "true")
    };
    ($t:literal, $v:literal, $extra:literal) => {
        concat!(
            "exists (select 1 from catalog.tag_run_titles rt join catalog.tag_runs r on r.id = rt.run_id
                      where rt.title_id = ", $t, ".id and r.mode = 'batch' and r.vocab_version = ", $v, " and rt.error is null and ", $extra, ")"
        )
    };
}

/// SQL-выражение «история тайтла» для подбора: франшиза каталога, а у манги (во франшизы она не входит) — франшиза её экранизации по общему слагу
/// (`titles.series_key`) или, если экранизации в каталоге нет, минус наименьший id манги с тем же слагом. `null` — тайтл сам себе история.
#[macro_export]
macro_rules! story_of {
    ($t:literal) => {
        concat!(
            "coalesce((select sf.franchise_id from catalog.franchise_titles sf where sf.title_id = ",
            $t,
            ".id), (select sk.franchise_id from catalog.franchise_keys sk where sk.provider = 'shikimori' and sk.key = ",
            $t,
            ".series_key), (select -min(ss.id) from catalog.titles ss where ss.series_key = ",
            $t,
            ".series_key))"
        )
    };
}

/// SQL-предикат «тайтл — голова своей франшизы»: самый ранний по дате выхода (затем по id) тайтл франшизы либо тайтл без франшизы (псевдоним `catalog.titles` — аргумент).
/// Единственное место правила: по головам считаются кандидаты офлайн-оценки и выборка пилота разметки.
#[macro_export]
macro_rules! franchise_head {
    ($t:literal) => {
        concat!(
            "(not exists (select 1 from catalog.franchise_titles f0 where f0.title_id = ",
            $t,
            ".id)
               or ",
            $t,
            ".id = (select f2.title_id from catalog.franchise_titles f1
                          join catalog.franchise_titles f2 on f2.franchise_id = f1.franchise_id
                          join catalog.titles t2 on t2.id = f2.title_id
                          where f1.title_id = ",
            $t,
            ".id order by t2.aired_on nulls last, t2.id limit 1))"
        )
    };
}

/// SQL-условие «тайтл исключён: 18+, скрыт или не аниме» (без проверки `synced_at`): для мест, где важны только флаги (сопоставление записей
/// источника, расписание). Часть единого правила: `visible!` = «не исключён» + «проверен воркером».
#[macro_export]
macro_rules! excluded {
    ($t:literal) => {
        concat!(
            "(",
            $t,
            ".is_adult or ",
            $t,
            ".is_hidden or ",
            $t,
            ".media_type <> 'anime')"
        )
    };
}

/// SQL-условие фильтра «только отслеживаемые» (отслеживается тайтл, на который у пользователя есть подписка на выход серий или на русскую озвучку).
/// Аргументы: выражение — идентификатор пользователя, выражение — идентификатор тайтла, параметр-флаг (`$N`; `false` или `null` — условие выключено).
/// Единственное место правила: подставляется во все списки дневника (записи и группы).
#[macro_export]
macro_rules! tracked_cond {
    ($user:literal, $title:literal, $flag:literal) => {
        concat!(
            "(",
            $flag,
            "::boolean is not true or exists (select 1 from notify.subscriptions ns where ns.user_id = ",
            $user,
            " and ns.title_id = ",
            $title,
            " and ns.state in ('active', 'finishing')) or exists (select 1 from diary.dub_subscriptions ds where ds.user_id = ",
            $user,
            " and ds.title_id = ",
            $title,
            "))"
        )
    };
}

/// Сколько отмечено на самом деле: у манги главы, знакомые только по аниме, прочитанными не считаются. Аргумент — псевдоним `diary.entries`.
#[macro_export]
macro_rules! read_progress {
    ($e:literal) => {
        concat!(
            "(",
            $e,
            ".progress - least(",
            $e,
            ".known_chapters, ",
            $e,
            ".progress))"
        )
    };
}

/// Колонки краткой карточки тайтла (`TitleBriefRow`, алиасы `t_*`); аргумент — псевдоним `catalog.titles`. Единственное место,
/// где решается, какие поля тайтла и как попадают в ответ: все выборки «запись/подписка/рекомендация + тайтл» берут эту строку.
#[macro_export]
macro_rules! title_brief_cols {
    ($t:literal) => {
        concat!(
            $t,
            ".id as t_id, coalesce(",
            $t,
            ".name_ru, ",
            $t,
            ".name_orig) as t_name, ",
            $t,
            ".name_orig as t_name_orig, ",
            $t,
            ".kind as t_kind,
             extract(year from ",
            $t,
            ".aired_on)::int as t_year, ",
            $t,
            ".release_status as t_release_status,
             ",
            $t,
            ".episodes_total as t_episodes_total, ",
            $t,
            ".episodes_aired as t_episodes_aired, ",
            $t,
            ".media_type as t_media_type, ",
            $t,
            ".chapters_total as t_chapters_total, ",
            $t,
            ".volumes_total as t_volumes_total,
             ",
            $t,
            ".score::float8 as t_score, ",
            $t,
            ".poster_url as t_poster_url"
        )
    };
}

/// Местные часы пользователя для тихих часов: `ln` — местная дата-время, `lt` — местное время суток. Подставляется как
/// `cross join lateral {local_clock!("u")} l` (`u` — псевдоним `hub.users`). Часть единого правила тихих часов: см. [`in_quiet_hours`].
#[macro_export]
macro_rules! local_clock {
    ($u:literal) => {
        concat!(
            "(select (now() at time zone ",
            $u,
            ".timezone) as ln, (now() at time zone ",
            $u,
            ".timezone)::time as lt)"
        )
    };
}

/// SQL-предикат «полноценный сериал»: только такие тайтлы считаются сезонами. Фильмы, спешлы и короткие ролики — нет.
#[macro_export]
macro_rules! full_series {
    ($t:literal) => {
        concat!(
            "(",
            $t,
            ".kind in ('tv', 'ona') and coalesce(",
            $t,
            ".duration_min, 24) >= 15)"
        )
    };
}

/// SQL-выражение «название тайтла на языке» (`t` — псевдоним `catalog.titles`, `lang` — параметр или колонка): русское лежит в тайтле, другие — в
/// `title_texts` и `title_names`. Перевода нет — оригинал латиницей, а не русское название (`docs/i18n-design.md`).
#[macro_export]
macro_rules! title_name {
    ($t:literal, $lang:literal) => {
        concat!(
            "(case when ",
            $lang,
            " = 'ru' then coalesce(",
            $t,
            ".name_ru, ",
            $t,
            ".name_orig) else coalesce(
                (select x.name from catalog.title_texts x where x.title_id = ",
            $t,
            ".id and x.lang = ",
            $lang,
            "),
                (select n.name from catalog.title_names n where n.title_id = ",
            $t,
            ".id and n.lang = ",
            $lang,
            "
                 order by n.kind = 'main' desc, n.id limit 1),
                ",
            $t,
            ".name_orig) end)"
        )
    };
}

/// SQL-условие «человеку предлагаем русскую озвучку» (`u` — псевдоним `hub.users`): его выбор, а без выбора — у русского языка да, у остальных нет.
/// Единственное место правила (`docs/i18n-design.md`); в Rust его спрашивает `services::dubs`.
#[macro_export]
macro_rules! ru_dubs {
    ($u:literal) => {
        concat!(
            "(coalesce(",
            $u,
            ".dubs, case ",
            $u,
            ".language when 'ru' then 'ru' else 'none' end) = 'ru')"
        )
    };
}

/// SQL-условие «сейчас тихие часы пользователя» (`us` — псевдоним `hub.user_settings`, `l` — [`local_clock`]). Единственное место этого правила:
/// граница `quiet_to` не входит, окно через полночь (`quiet_from > quiet_to`) поддерживается, одна пустая граница — тихих часов нет.
#[macro_export]
macro_rules! in_quiet_hours {
    ($us:literal, $l:literal) => {
        concat!(
            "(case when ",
            $us,
            ".quiet_from is null or ",
            $us,
            ".quiet_to is null then false
                   when ",
            $us,
            ".quiet_from <= ",
            $us,
            ".quiet_to then ",
            $l,
            ".lt >= ",
            $us,
            ".quiet_from and ",
            $l,
            ".lt < ",
            $us,
            ".quiet_to
                   else ",
            $l,
            ".lt >= ",
            $us,
            ".quiet_from or ",
            $l,
            ".lt < ",
            $us,
            ".quiet_to end)"
        )
    };
}

/// SQL-выражение «когда кончатся ближайшие тихие часы» (`timestamptz`; `u` — псевдоним `hub.users`). Имеет смысл, когда [`in_quiet_hours`] истинно.
#[macro_export]
macro_rules! quiet_hours_end {
    ($us:literal, $l:literal, $u:literal) => {
        concat!(
            "((case when ",
            $us,
            ".quiet_from <= ",
            $us,
            ".quiet_to or ",
            $l,
            ".lt < ",
            $us,
            ".quiet_to then ",
            $l,
            ".ln::date else ",
            $l,
            ".ln::date + 1 end)
              + ",
            $us,
            ".quiet_to) at time zone ",
            $u,
            ".timezone"
        )
    };
}

/// CTE `tracked(title_id)` — тайтлы, расписание выхода которых нужно знать: активные подписки на выход серий и записи дневника «Смотрю».
/// Единственное место правила «чьё расписание собираем и показываем»: суточный сбор и самовосстановление воркера берут все тайтлы
/// (`tracked_titles!()`), экран расписания — тайтлы одного пользователя (`tracked_titles!("$1")`, аргумент — SQL-параметр с id пользователя).
/// Макрос, а не const, чтобы SQL оставался литералом (sqlx 0.9 не принимает динамические строки).
#[macro_export]
macro_rules! tracked_titles {
    () => {
        $crate::tracked_titles!(@cte "true", "true")
    };
    ($user:literal) => {
        $crate::tracked_titles!(
            @cte
            concat!("s.user_id = ", $user),
            concat!("e.user_id = ", $user)
        )
    };
    (@cte $subs:expr, $entries:expr) => {
        concat!(
            "tracked as (
                select s.title_id from notify.subscriptions s where s.state = 'active' and s.kind = 'release' and ",
            $subs,
            "
                union
                select e.title_id from diary.entries e where e.status = 'watching' and ",
            $entries,
            ")"
        )
    };
}
