use utoipa::{
    Modify, OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
};

use crate::{
    auth::{ON_BEHALF_OF_HEADER, SERVICE_TOKEN_HEADER},
    error::Problem,
    routes::system,
    services::{
        admin as admin_svc, billing, bots, catalog, diary, entitlements, friends, notify,
        referrals, schedule, users,
    },
};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Anime Hub API",
        description = "Внутренний API хаба экосистемы Telegram-ботов: пользователь, тариф и лимиты, платежи Stars, события.\n\n\
            Авторизация: `X-Service-Token` (токен бота, у каждого свой). Пользовательские эндпоинты требуют `X-On-Behalf-Of` \
            (Telegram id): пользователь создаётся при первом обращении. Те же пользовательские эндпоинты доступны сайту по сессии \
            (cookie `__Host-session`, вход — `/v1/auth/*`); изменяющие запросы по сессии несут `X-Requested-With: anime-hub`. Необязательные заголовки: `X-Request-Id` (сквозной), \
            `X-Referral-Code` (учитывается, только если запрос создал пользователя). Ошибки: `application/problem+json`."
    ),
    paths(
        crate::routes::admin_panel::user_achievements,crate::routes::admin_panel::achievement_rules,crate::routes::admin_panel::upload_achievement_icon,crate::routes::admin_panel::achievement_frames,crate::routes::admin_panel::achievement_titles,crate::routes::admin_panel::admin_achievement_art,crate::routes::achievements::art,crate::routes::admin_panel::put_achievement_rule,crate::routes::admin_panel::set_user_achievement,
        crate::routes::stories::site_stories,
        crate::routes::stories::site_news,
        crate::routes::stories::site_story,
        crate::routes::stories::admin_stories,
        crate::routes::stories::admin_story,
        crate::routes::stories::admin_put_story,
        crate::routes::achievements::my_achievements,
        system::health, system::ready, system::ping, system::test_event,
        crate::routes::auth::login_config, crate::routes::auth::login, crate::routes::auth::logout, crate::routes::auth::logout_all,
        crate::routes::me::get_me, crate::routes::me::patch_me, crate::routes::me::put_settings,
        crate::routes::me::bot_state, crate::routes::me::get_entitlements, crate::routes::me::get_feature,
        crate::routes::me::post_usage, crate::routes::me::get_referrals,
        crate::routes::catalog::list_bots, crate::routes::catalog::register_self, crate::routes::catalog::list_plans,
        crate::routes::payments::create_invoice, crate::routes::payments::pre_checkout, crate::routes::payments::successful,
        crate::routes::payments::refund, crate::routes::payments::by_charge, crate::routes::payments::subscription,
        crate::routes::payments::auto_renew,
        crate::routes::diary::summary, crate::routes::diary::list, crate::routes::diary::list_groups, crate::routes::diary::get_franchise, crate::routes::diary::list_franchises, crate::routes::diary::activity, crate::routes::diary::get_list_view, crate::routes::diary::put_list_view, crate::routes::diary::get_facets, crate::routes::diary::entry_neighbors, crate::routes::diary::add_franchise, crate::routes::diary::add_franchise_from_source, crate::routes::diary::put_title_source, crate::routes::diary::put_franchise_source, crate::routes::diary::create, crate::routes::diary::get,
        crate::routes::diary::create_from_source, crate::routes::diary::list_dub_subscriptions,
        crate::routes::diary::list_watch_links, crate::routes::diary::get_watch_link, crate::routes::diary::put_watch_link, crate::routes::diary::delete_watch_link, crate::routes::moderation::put_site_verdict,
        crate::routes::friends::list, crate::routes::friends::get, crate::routes::friends::remove, crate::routes::friends::put_prefs, crate::routes::friends::block,
        crate::routes::friends::list_blocks, crate::routes::friends::unblock, crate::routes::friends::create_invite, crate::routes::friends::list_invites,
        crate::routes::friends::revoke_invite, crate::routes::friends::preview_invite, crate::routes::friends::accept_invite,
        crate::routes::friends::get_settings, crate::routes::friends::friend_diary, crate::routes::friends::friend_history, crate::routes::friends::title_friends, crate::routes::friends::send_share, crate::routes::friends::incoming_shares, crate::routes::friends::accept_share, crate::routes::friends::decline_share, crate::routes::friends::put_settings, crate::routes::friends::unnamed, crate::routes::friends::put_names,
        crate::routes::schedule::get,
        crate::routes::recommend::continuations,
        crate::routes::arena::status,
        crate::routes::arena::start,
        crate::routes::arena::list,
        crate::routes::arena::get,
        crate::routes::arena::turn,
        crate::routes::arena::vote,
        crate::routes::arena::stats,
        crate::routes::arena::settings,
        crate::routes::tags::overview,
        crate::routes::tags::start_run,
        crate::routes::tags::batch_preview,
        crate::routes::tags::manual_instructions,
        crate::routes::tags::manual_next,
        crate::routes::tags::manual_import,
        crate::routes::tags::start_batch,
        crate::routes::tags::list_runs,
        crate::routes::tags::get_run,
        crate::routes::tags::review_page,
        crate::routes::tags::review_save,
        crate::routes::tags::run_metrics,
        crate::routes::arena::put_setting,
        crate::routes::identify::status,
        crate::routes::profile::mine,
        crate::routes::profile::of_friend, crate::routes::profile::settings, crate::routes::profile::put_settings,
        crate::routes::identify::find,
        crate::routes::recommend::browse,
        crate::routes::recommend::facets, crate::routes::recommend::taste, crate::routes::recommend::taste_export,
        crate::routes::recommend::on_hold, crate::routes::recommend::evaluation, crate::routes::recommend::co_watch_status, crate::routes::recommend::co_watch_start, crate::routes::recommend::dismissed_list, crate::routes::recommend::dismiss, crate::routes::recommend::restore,
        crate::routes::notify::list, crate::routes::notify::get_title, crate::routes::notify::subscribe, crate::routes::notify::unsubscribe,
        crate::routes::notify::get_settings, crate::routes::notify::put_settings, crate::routes::notify::ack,
        crate::routes::diary::subscribe_dub, crate::routes::diary::unsubscribe_dub, crate::routes::diary::patch, crate::routes::diary::delete, crate::routes::diary::stats,
        crate::routes::diary::get_settings, crate::routes::diary::put_settings,
        crate::routes::diary::start_import, crate::routes::diary::start_import_file, crate::routes::diary::active_import, crate::routes::diary::get_import,
        crate::routes::titles::search, crate::routes::titles::title,
        crate::routes::titles::sources, crate::routes::titles::source_search, crate::routes::titles::source_franchise, crate::routes::titles::source_title,
        crate::routes::auth_admin::status, crate::routes::auth_admin::session, crate::routes::passkey::login_options, crate::routes::passkey::login_verify, crate::routes::passkey::list, crate::routes::passkey::register_options, crate::routes::passkey::register, crate::routes::passkey::remove, crate::routes::auth_admin::verify, crate::routes::auth_admin::logout, crate::routes::site::get, crate::routes::site::admin_get, crate::routes::site::admin_put, crate::routes::admin::me, crate::routes::admin::view_user, crate::routes::admin::grant, crate::routes::admin::revoke, crate::routes::admin_panel::users_list, crate::routes::admin_panel::user_block, crate::routes::admin_panel::user_unblock, crate::routes::admin_panel::payments_list, crate::routes::admin_panel::overview, crate::routes::admin_panel::system,
        crate::routes::admin::catalog_providers, crate::routes::admin::catalog_provider_switch, crate::routes::admin::features, crate::routes::admin::feature_switch, crate::routes::admin::catalog_quarantine, crate::routes::admin::franchise_coverage,
        crate::routes::admin::catalog_quarantine_ignore, crate::routes::admin::catalog_pin,
        crate::routes::admin::catalog_unlink, crate::routes::admin::franchise_detach, crate::routes::admin::franchise_allow, crate::routes::admin::franchise_dissolve, crate::routes::admin::catalog_purge,
    ),
    components(schemas(
        crate::services::stories::StoryStatus, crate::services::stories::SlideLayout, crate::services::stories::StorySlide,
        crate::services::stories::StoryCard, crate::services::stories::PutStory, crate::services::stories::Story, crate::services::stories::StoryPage,
        diary::achievements::AchievementRarity,diary::achievements::SecretDetails,diary::achievements::management::SetAchievement,diary::achievements::rules_admin::RuleView,diary::achievements::icons::IconInfo,diary::achievements::picker::PickerItem,diary::achievements::custom::Replies,crate::routes::admin_panel::FrameView,diary::achievements::rules_admin::PutRule,diary::achievements::shelf::Shelf,diary::achievements::shelf::ShelfItem,
        diary::achievements::management::AchievementAction,diary::achievements::management::AchievementChange,
        diary::achievements::AchievementMetric, diary::achievements::Achievement, diary::achievements::Achievements,
        Problem, crate::routes::admin::ProviderSwitchBody, crate::routes::admin::FeaturesList, crate::services::providers::switches::FeatureStatus, crate::routes::auth_admin::AdminStatus, crate::routes::passkey::PasskeyOptions, crate::routes::passkey::PasskeyLoginBody, crate::routes::passkey::PasskeyRegisterBody, crate::services::admin_passkeys::PasskeyView, crate::routes::auth::TelegramLoginConfig, crate::routes::auth::TelegramLoginBody, crate::routes::auth::TelegramFieldValue, system::Health, system::Ready, system::Pong, system::TestEventRequest, system::TestEventAccepted,
        users::Profile, users::Settings, users::PatchProfile, users::PutSettings, users::BotEvent, users::BotStateRequest, users::BotState,
        bots::BotInfo, bots::RegisterSelf,
        entitlements::Entitlements, entitlements::PlanState, entitlements::FeatureState, entitlements::UsageRequest, entitlements::UsageResult,
        referrals::ReferralInfo, referrals::RewardInfo,
        billing::PlanInfo, billing::PlanFeature, billing::SubscriptionInfo, billing::InvoiceRequest, billing::Invoice,
        billing::PreCheckoutRequest, billing::PreCheckoutDecision, billing::SuccessfulPaymentRequest, billing::RecordedPayment,
        billing::RefundRequest, billing::RefundResult, billing::PaymentLookup, billing::PaymentSubscription, billing::AutoRenewRequest,
        catalog::source_search::SourceList, catalog::source_search::SourceInfo, catalog::source_search::SourceSearchPage,
        catalog::source_add::SourceCard, catalog::source_add::AddFromSource, catalog::personal::TitleSource, catalog::title_source::PutTitleSource, catalog::title_source::TitleSourceResult, catalog::title_source::FranchiseOffer, catalog::title_source::FranchiseSourceResult, catalog::franchise_add::AddAll, catalog::franchise_add::AddAllResult, catalog::franchise_add::AddFromSourceFranchise, catalog::franchise::KindCount,
        catalog::source_search::SourceHit, catalog::source_search::HitName, catalog::source_search::FranchiseGroup, catalog::franchise::FranchisePage, catalog::source_search::SearchStatus,
        crate::services::providers::config::PolicyStatus, crate::services::providers::config::Attribution,
        catalog::SearchItem, catalog::SearchPage, catalog::TitleCard, catalog::TitleDetails, catalog::upcoming::UpcomingEpisode, diary::Status, diary::EntryData,
        catalog::brief::TitleBrief, diary::entries::Entry, diary::entries::CreateResult, diary::entries::CreateEntry,
        diary::entries::PatchEntry, diary::groups::GroupedPage, diary::groups::GroupedItem, diary::groups::DiaryFranchise, diary::activity::Activity, diary::activity::ActivityDay, diary::activity::Streak, diary::chips::FranchiseChip, diary::chips::FranchiseChips, diary::groups::FranchiseView, diary::groups::FranchiseTitle, diary::entries::StatusCounts, diary::entries::Summary, diary::entries::EntryPage,
        diary::entries::Sort, diary::stats::Period, diary::stats::GenreCount, diary::stats::Stats,
        crate::routes::friends::SendShare, friends::shares::SendResult, friends::shares::IncomingShare, friends::shares::ShareAcceptResult,
        friends::view::FriendEntry, friends::view::FriendDiary, friends::view::FriendEvent, friends::view::FriendHistory, friends::view::TitleFriend, friends::view::TitleFriends,
        friends::links::FriendItem, friends::links::FriendList, friends::links::PutPrefs, friends::links::PrefLevel, friends::names::UnnamedFriends, friends::names::UnnamedFriend, friends::names::PutNames, friends::names::TelegramName, friends::names::NamesSaved, friends::access::Level, friends::blocks::BlockItem,
        friends::invites::CreateInvite, friends::invites::InviteCreated, friends::invites::InviteItem, friends::invites::CodeBody,
        friends::invites::InvitePreview, friends::invites::AcceptResult, friends::settings::FriendSettings, friends::settings::PutFriendSettings,
        notify::Subscription, notify::Subscriptions, notify::NotifySettings, notify::BotReach, notify::TitleNotify, notify::PutSubscription, notify::PutNotifySettings,
        notify::AckAction, notify::AckRequest, notify::AckResult,
        crate::routes::admin::AdminMe, crate::services::admin_users::UserList, crate::services::admin_users::UserListItem, crate::services::admin_users::UserCounts, crate::services::admin_users::ReasonBody, crate::services::admin_users::BlockResult, crate::services::admin_payments::PaymentList, crate::services::admin_payments::PaymentListItem, crate::services::admin_payments::PaymentTotals, crate::services::admin_overview::Overview, crate::services::admin_overview::OverviewUsers, crate::services::admin_overview::OverviewMoney, crate::services::admin_overview::DayCount, crate::services::admin_overview::SystemInfo, crate::services::admin_overview::TableInfo, crate::services::site::Appearance, crate::services::site::PutAppearance, crate::services::catalog::admin_coverage::FranchiseCoverage, crate::services::catalog::admin_coverage::ProviderCoverage, crate::services::recommend::continuations::Continuations, crate::services::recommend::continuations::Continuation, crate::routes::arena::ArenaTextBody, crate::routes::arena::ArenaStartBody, crate::services::arena::Persona, crate::routes::arena::ArenaVoteBody, crate::services::arena::ArenaStatus, crate::services::arena::ArenaBattle, crate::services::arena::ArenaBattleList, crate::services::arena::ArenaModelStats, crate::services::arena::ArenaStats, crate::routes::tags::TagsOverview, crate::routes::tags::VocabEntry, crate::services::tags::runs::StartRun, crate::services::tags::batch::StartBatch, crate::services::tags::batch::BatchPreview, crate::services::tags::manual::ManualInstructions, crate::services::tags::manual::ManualCards, crate::services::tags::manual::ManualImport, crate::services::tags::manual::ManualImportResult, crate::services::tags::runs::TagRunView, crate::services::tags::review::TagReviewPage, crate::services::tags::review::TagReviewItem, crate::services::tags::review::TagReviewTag, crate::services::tags::review::PutTagReview, crate::services::tags::metrics::TagRunMetrics, crate::services::tags::metrics::ErrorReason, crate::services::tags::metrics::TagPrecision, crate::services::tags::metrics::MissingNote, crate::services::tags::metrics::TagAgreement, crate::services::tags::metrics::TagPredictability, crate::services::arena::ArenaSettings, crate::services::arena::ArenaModelSetting, crate::services::arena::PutArenaSetting, crate::services::llm::Usage, crate::services::friends::profile::PersonProfile, crate::services::friends::profile_settings::ProfileSettings, crate::services::friends::profile_settings::PutProfileSettings, crate::services::friends::profile::ProfileStats, crate::services::friends::profile::ProfileWatching, crate::services::friends::profile::ProfileFavorite, crate::services::friends::profile::ProfileGenre, crate::services::identify::IdentifyResponse, crate::services::identify::IdentifyItem, crate::services::identify::IdentifyStatus, crate::services::recommend::browse::Recommendations, crate::services::recommend::browse::Recommendation, crate::services::recommend::order::MatchedTag, crate::services::recommend::browse::Tag, crate::services::recommend::facets::Facets, crate::services::recommend::facets::GenreOption, crate::services::recommend::facets::TagOption, crate::services::recommend::taste_summary::TasteSummary, crate::services::recommend::taste_summary::TasteGenre, crate::services::recommend::taste_summary::TasteTag, crate::services::recommend::taste_summary::TasteFit, crate::services::recommend::taste_export::TasteExport, crate::services::recommend::taste_export::ExportEntry, crate::services::recommend::taste_export::ExportFeature, crate::services::recommend::taste_export::ExportGenre, crate::services::recommend::on_hold::OnHoldTitles, crate::services::recommend::evaluation::Evaluation, crate::services::recommend::evaluation::EvalModel, crate::services::recommend::co_watch_sync::CoWatchStatus, crate::services::recommend::on_hold::OnHoldItem, crate::services::recommend::dismissals::DismissedList, crate::services::recommend::dismissals::Dismissed, crate::services::recommend::tag_filters::TagBadge, crate::services::recommend::mood::Mood, schedule::Schedule, schedule::ScheduleDay, schedule::ScheduleItem, schedule::ScheduleKind,
        diary::entries::EntryNeighbors, diary::stats::MonthPoint, diary::list_view::ListView, diary::list_view::DiaryFacets, diary::list_view::GenreFacet,
        diary::dub::DubSubscription, diary::dub::DubSubscriptions, diary::dub::DubSubscribeResult,
        diary::settings::DiarySettings, diary::settings::PutDiarySettings,
        diary::watch_link::WatchLink, diary::watch_link::WatchLinks, diary::watch_link::TitleWatchLink, diary::watch_link::PutWatchLink, diary::watch_link::PutVerdict, diary::watch_link::Verdict, diary::watch_link::SiteReview,
        diary::imports::StartImport, diary::imports::ImportJob, diary::imports::ActiveImport,
        admin_svc::GrantRequest, admin_svc::RevokeResult, admin_svc::AdminUserView, admin_svc::PaymentBrief,
        catalog::admin::ProvidersHealth, catalog::admin::QuarantineItem, catalog::admin::QuarantineSource, catalog::admin::QuarantineCandidate, catalog::admin::QuarantineList,
        catalog::admin::PinBody, catalog::admin::UnlinkBody, catalog::admin::UnlinkResult, catalog::admin::DetachBody, catalog::franchise_link::DetachResult, catalog::franchise_link::DissolveResult,
        catalog::admin::PurgeBody, catalog::admin::PurgeResult,
        crate::services::providers::ProviderStatus, crate::services::providers::Capabilities,
        crate::services::providers::gate::ProviderHealth, crate::services::providers::gate::DayCalls, crate::services::providers::config::ProviderUnavailable, crate::services::providers::gate::BreakerState,
    )),
    modifiers(&SecurityAddon),
    tags(
        (name = "system", description = "Служебные эндпоинты"),
        (name = "auth", description = "Вход на сайт: виджет Telegram Login, выход. Без токена сервиса"),
        (name = "me", description = "Пользователь: профиль, настройки, связь с ботом, рефералы"),
        (name = "entitlements", description = "Тариф, фичи и лимиты"),
        (name = "bots", description = "Реестр ботов"),
        (name = "billing", description = "Тарифы"),
        (name = "payments", description = "Платежи Telegram Stars (scope payments, только бот-хаб)"),
        (name = "diary", description = "Дневник просмотра: записи, статистика, настройки, импорт"),
        (name = "friends", description = "Друзья: связи по приглашению, блокировка, видимость, отправка тайтла"),
        (name = "schedule", description = "Расписание выхода серий по дневнику и подпискам"),
        (name = "recommendations", description = "Персональные рекомендации (за флагом `recommendations`)"),
        (name = "profile", description = "Профиль человека: свой и друга по выданному им уровню видимости"),
        (name = "identify", description = "Поиск тайтла по кадру «Что за аниме» (за флагом `identify`)"),
        (name = "site", description = "Внешний вид сайта: праздник, сезон, эффекты (выбор администратора)"),
        (name = "notify", description = "Уведомления о выходе серий: подписка, время уведомления, реакция"),
        (name = "catalog", description = "Каталог тайтлов: поиск и карточка (без 18+ и скрытых)"),
        (name = "moderation", description = "Проверка сайтов из ссылок «где смотрел» (scope moderation, только бот модерации)"),
        (name = "admin", description = "Админка (scope admin): подписки, источники каталога, карантин, ручные соответствия"),
    )
)]
pub struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "service_token",
            SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::with_description(
                SERVICE_TOKEN_HEADER,
                "Токен сервиса (у каждого бота свой). Права токена: bot, payments, admin, moderation.",
            ))),
        );
        components.add_security_scheme(
            "on_behalf_of",
            SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::with_description(
                ON_BEHALF_OF_HEADER,
                "Telegram id пользователя, от имени которого действует бот. Пользователь создаётся при первом обращении.",
            ))),
        );
    }
}
