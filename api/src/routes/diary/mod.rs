//! Дневник просмотра: записи, сводка, статистика, настройки, импорт. Хендлеры тонкие, правила — в `services::diary`.

use crate::{
    auth::AuthContext,
    error::{ApiError, Problem},
    http::extract::{ApiJson, ApiPath, ApiQuery},
    routes::titles::MediaParams,
    services::catalog::{
        self,
        franchise_add::{self, AddAll, AddAllResult, AddFromSourceFranchise},
        source_add::{self, AddFromSource},
        title_source::{self, FranchiseSourceResult, PutTitleSource, TitleSourceResult},
    },
    services::diary::{
        Status,
        activity::{self, Activity},
        chips::{self, FranchiseChips},
        dub::{self, DubSubscribeResult, DubSubscriptions},
        entries::{
            self, CreateEntry, CreateResult, Entry, EntryNeighbors, EntryPage, ListFilter,
            PatchEntry, Sort, Summary,
        },
        groups::{self, FranchiseView, GroupedPage},
        import_file,
        imports::{self, ActiveImport, ImportJob, StartImport},
        list_view::{self, DiaryFacets, ListView},
        manga_invite::{self, AnswerInvite, InviteAnswered},
        settings::{self, DiarySettings, PutDiarySettings},
        stats::{self, Period, Stats},
    },
    services::providers::MediaType,
    state::AppState,
};
use axum::{Json, body::Bytes, extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::IntoParams;

mod records;
#[allow(unused_imports)]
pub use records::*;
mod commands;
#[allow(unused_imports)]
pub use commands::*;
mod franchises;
#[allow(unused_imports)]
pub use franchises::*;
mod watch_links;
#[allow(unused_imports)]
pub use watch_links::*;
mod stats_settings;
#[allow(unused_imports)]
pub use stats_settings::*;
mod import_jobs;
#[allow(unused_imports)]
pub use import_jobs::*;
mod dub_subs;
#[allow(unused_imports)]
pub use dub_subs::*;
mod title_sources;
#[allow(unused_imports)]
pub use title_sources::*;
