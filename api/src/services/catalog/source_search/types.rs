use super::*;

/// Размер страницы живого поиска по умолчанию.
pub const DEFAULT_PAGE_SIZE: i64 = 8;

/// Глубже этой страницы не листаем: дальше только нагрузка на чужой API.
pub const MAX_PAGE: i64 = 10;

#[derive(Debug, Serialize, ToSchema)]
pub struct SourceInfo {
    /// Код источника для `source` в запросах: `shikimori`, `anilist`, `mal`, `anilibria`.
    pub code: String,
    /// Официальное название источника (данные, а не оформление).
    pub name: String,
    /// Статус допуска из политики: `confirmed` или `owner_accepted` (остальные не попадают в список).
    pub policy: PolicyStatus,
    pub capabilities: Capabilities,
    /// Обязательная атрибуция из условий источника; оформление — на слое отображения.
    pub attribution: Option<Attribution>,
    /// Отдаётся ли адрес изображения (`false` — слой отображения изображения не получает).
    pub images: bool,
    /// Можно ли сохранять тайтл из этого источника при добавлении в дневник.
    pub store_on_add: bool,
    /// Размер страницы по умолчанию.
    pub page_size: i64,
    /// Есть ли у источника каталог манги (и включена ли манга).
    pub manga: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SourceList {
    /// Источники, доступные пользователю для поиска, в порядке приоритета. Пусто — живого поиска нет (остаётся поиск по каталогу).
    pub sources: Vec<SourceInfo>,
    /// Источник по умолчанию: из настроек пользователя, иначе общий (`null`, если список пуст). В него идёт поиск, когда в каталоге пусто.
    pub default_source: Option<String>,
    /// Манга включена: экраны показывают раздел «Манга».
    pub manga: bool,
    /// Источник вышедших глав включён: у манги есть уведомления о новых главах.
    pub chapters: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SearchStatus {
    /// Есть результаты.
    Ok,
    /// Источник ответил, результатов нет (или все скрыты правилом 18+).
    Empty,
    /// Источник сейчас недоступен (сеть, выключатель, ошибка ответа).
    Unavailable,
    /// Лимит: общий лимитер источника, пауза после 429 или квота пользователя.
    RateLimited,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HitName {
    pub name: String,
    /// Код языка (`ru`, `en`, `ja`), если источник его указал.
    pub lang: Option<String>,
    /// `main` — основное на языке источника, `orig` — оригинальное (ромадзи), `synonym`.
    pub kind: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SourceHit {
    pub source: String,
    /// Идентификатор тайтла у источника.
    pub external_id: String,
    /// Название для показа: язык профиля → ромадзи → оригинал → любое (выбор сделан на сервере).
    pub display_name: String,
    pub names: Vec<HitName>,
    pub kind: Option<String>,
    pub year: Option<i32>,
    pub episodes_total: Option<i32>,
    /// Возрастной признак источника как есть (`pg_13`, `R16_PLUS`, ...); 18+ в результатах не бывает.
    pub age_rating: Option<String>,
    /// Адрес изображения источника, только если политика разрешает показ (`images`).
    pub image_url: Option<String>,
    /// Тайтл уже есть в каталоге (определено по идентификаторам: своему и перекрёстным), иначе `null`.
    pub title_id: Option<i64>,
    /// Статус записи пользователя по этому тайтлу (по идентификаторам, не по названию).
    pub in_diary: Option<Status>,
    /// Можно ли добавить результат в дневник. Известно заранее, чтобы слой отображения не предлагал невозможное.
    pub can_add: bool,
    /// Причина отказа при `can_add = false`: `store_on_add_disabled` или `no_creatable_id`.
    pub can_add_reason: Option<String>,
    /// Есть ли смысл предлагать подписку на выход русской озвучки: функция включена, источник расписания озвучки допущен и у тайтла он есть.
    pub dub_subscription_available: bool,
    /// Франшиза, к которой источник относит тайтл (`<источник>:<ключ>`); `null`, если источник франшизы не сообщил.
    /// Тайтлы с одинаковым ключом — одна франшиза.
    pub group_key: Option<String>,
    /// Побочная история: спешл, ONA/OVA, пересказ, спин-офф, клип или саундтрек вне основной цепочки продолжений. Заполняется только в составе
    /// франшизы (`source-franchise`); в результатах поиска всегда `false`.
    pub side_story: bool,
    /// Главы и тома; поля нет — это аниме.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manga: Option<MangaBrief>,
}

/// Результаты страницы, сгруппированные по франшизам: для режима «по франшизам». Группа — тайтлы страницы с одним `group_key`;
/// тайтл без франшизы — группа из одного тайтла (`group_key = null`). Порядок — по первому появлению на странице.
#[derive(Debug, Serialize, ToSchema)]
pub struct FranchiseGroup {
    pub group_key: Option<String>,
    /// Название группы: название для показа первого (самого подходящего) тайтла группы.
    pub name: String,
    /// Сколько тайтлов страницы вошло в группу.
    pub titles: i64,
    /// Сколько из них уже в дневнике.
    pub in_diary: i64,
    /// Источник и идентификатор тайтла, по которому открывать франшизу (`GET /v1/catalog/source-franchise`).
    pub source: String,
    pub external_id: String,
    /// Франшиза каталога, если искали в каталоге: состав открывается по ней.
    pub franchise_id: Option<i64>,
    /// id тайтла в каталоге, если он там уже есть.
    pub title_id: Option<i64>,
    /// Принадлежность к франшизе неизвестна, пока не запросишь состав: источник не кладёт ключ франшизы в результаты поиска (AniLiberty),
    /// но состав по этому тайтлу отдаёт. Для источников с ключом в поиске (Shikimori) `false`: нет `group_key` — франшизы нет.
    pub lookup: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SourceSearchPage {
    /// Где искали: код источника или `catalog`. С ним запрашивают следующие страницы.
    pub source: String,
    pub status: SearchStatus,
    /// Стоит ли повторить запрос позже.
    pub retryable: bool,
    /// Через сколько секунд повторять (`null`, если неизвестно).
    pub retry_after_secs: Option<u64>,
    pub page: i64,
    pub has_more: bool,
    /// Ответ взят из кеша (источник не запрашивался).
    pub cached: bool,
    pub attribution: Option<Attribution>,
    pub items: Vec<SourceHit>,
    /// Те же результаты, сгруппированные по франшизам (для режима «по франшизам»).
    pub franchises: Vec<FranchiseGroup>,
}

pub struct Request<'a> {
    /// `None` — решает API.
    pub source: Option<&'a str>,
    pub query: &'a str,
    pub page: Option<i64>,
    pub limit: Option<i64>,
    /// Режим «по франшизам»: у источника, не называющего франшизу в результатах поиска, строки одной франшизы склеиваются, узнав её состав
    /// (не больше [`RESOLVE_LOOKUPS`] запросов состава на страницу, кеш Redis).
    pub group_franchises: bool,
    /// Аниме или манга.
    pub media: MediaType,
}

impl Request<'_> {
    /// Страница и её размер.
    pub(super) fn window(&self) -> Result<(i64, i64), ApiError> {
        let page = self.page.unwrap_or(1);
        let limit = self.limit.unwrap_or(DEFAULT_PAGE_SIZE);
        if !(1..=MAX_PAGE).contains(&page) || !(1..=MAX_PAGE_SIZE).contains(&limit) {
            return Err(ApiError::invalid(format!(
                "page must be 1..{MAX_PAGE} and limit 1..{MAX_PAGE_SIZE}"
            )));
        }
        Ok((page, limit))
    }
}
