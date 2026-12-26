package main

import (
	"log/slog"
	"strconv"
	"strings"
)

// callback_data кнопок: `<действие>[:<аргумент>...]`, не длиннее 64 байт (лимит Telegram), без состояния.
// Действия-изменения несут ЦЕЛЕВОЕ значение (`p:<тайтл>:<серия>`), а не «+1», поэтому двойной тап и повторная
// доставка апдейта дают то же состояние. Токен «назад» (`b`) собирается из точек, чтобы не содержать двоеточий.
const maxCallbackData = 64

const (
	actMenu            = "m"   // главное меню
	actList            = "ls"  // ls:<статус>:<сортировка>:<страница>
	actSearchAsk       = "sq"  // ждём текст поиска
	actSearchPg        = "sp"  // sp:<sid>:<страница> — страница результатов текущего поиска; прежняя форма sp:<страница> без sid тоже работает
	actSourceSw        = "sx"  // sx:<sid>:<источник> — переключить источник поиска (запрос не теряется)
	actFranchiseView   = "fv"  // fv:<франшиза каталога>:<назад> — записи пользователя в франшизе (строка группы в списке дневника)
	actSourcePick      = "so"  // so:<тайтл>:<назад> — выбор источника данных из карточки (тот же личный приоритет, что в настройках)
	actSourceSet       = "sz"  // sz:<источник|->:<тайтл>:<назад> — выбрать источник данных ЭТОГО тайтла и вернуться на карточку
	actFranchiseSource = "fz"  // fz:<франшиза>:<источник>:<тайтл>:<назад> — применить выбранный источник ко всей франшизе (после вопроса)
	actFranchiseAdd    = "fa"  // fa:<франшиза каталога>:<откуда пришли> — добавить в дневник весь состав франшизы
	actPrefSource      = "sr"  // sr:<источник|-> — предпочитаемый источник данных пользователя (- сбрасывает)
	actSearchMode      = "sg"  // sg:<sid>:<t|f> — режим выдачи: по тайтлам (t) или по франшизам (f)
	actFranchise       = "fr"  // fr:<источник>:<id у источника>:<страница состава>:<страница поиска> — состав франшизы
	actFranchiseCard   = "fk"  // fk:<источник>:<id у источника>:<страница поиска> — карточка франшизы из поиска: сводка, «добавить всё», состав
	actFranchiseSrcAdd = "fx"  // fx:<источник>:<id у источника>:<p|w>:<страница поиска> — добавить весь состав франшизы из карточки
	actMainOnlyCard    = "fm"  // fm:<источник>:<id у источника>:<0|1>:<страница поиска> — «только основная история» (целевое значение) на карточке франшизы
	actMainOnlyDiary   = "fn"  // fn:<франшиза каталога>:<0|1>:<откуда пришли> — то же на экране франшизы дневника
	actCardPages       = "fh"  // fh:<тайтл>:<назад>:<блок> — развёртка номеров записей франшизы (средняя кнопка «Пред · N / M · След» карточки), блок с нуля
	actFranchisePages  = "fg"  // fg:<источник>:<id у источника>:<страница состава>:<страница поиска>:<блок> — развёртка номеров страниц состава (блок с нуля)
	actNop             = "nop" // «пустая» кнопка (крайняя стрелка страниц): ничего не делает
	actSourceItem      = "ts"  // ts:<источник>:<id у источника>:<назад> — карточка результата, которого ещё нет в каталоге
	actSourceAdd       = "as"  // as:<источник>:<id у источника>:<p|w>:<назад> — добавить результат из источника в дневник
	actDubSet          = "bd"  // bd:<тайтл>:<0|1>:<назад> — подписаться (1) или отписаться (0) от выхода русской озвучки (целевое значение)
	actDubList         = "bl"  // список подписок на озвучку
	actTitle           = "t"   // t:<тайтл>:<назад>
	actInvite          = "iv"  // iv:<аниме>:<c|s|l>:<назад> — ответ маскоту, который зовёт в мангу: продолжить, с начала, не сейчас
	actKnownRead       = "kr"  // kr:<манга>:<назад> — главы, знакомые по аниме, прочитаны
	actAdd             = "a"   // a:<тайтл>:<p|w>:<назад>
	actProgress        = "p"   // p:<тайтл>:<серия>:<назад>
	actResetAsk        = "pz"  // pz:<тайтл>:<назад> — спросить, сбросить ли прогресс на 0
	actResetYes        = "py"  // py:<тайтл>:<назад> — подтверждено «с нуля»
	actNotifyAll       = "na"  // единое окно: все тайтлы, на которые включены уведомления (выход серий и озвучка)
	actNotifyMenu      = "nm"  // nm:<тайтл>:<назад> — подменю «Уведомления» тайтла
	actNotifySet       = "nv"  // nv:<тайтл>:<0|1>:<назад> — подписаться (1) или отписаться (0) от выхода серий (целевое значение)
	actNotifyDub       = "nd"  // nd:<тайтл>:<0|1>:<назад> — добавлять в уведомление абзац об озвучке (целевое значение)
	actNotifyLead      = "nl"  // nl:<тайтл>:<назад> — ввести время уведомления текстом (Pro)
	actNotifyOpen      = "nk"  // nk:<уведомление>:<тайтл> — «Перейти в дневник» из уведомления (реакция + карточка)
	actNotifyOff       = "nf"  // nf:<уведомление> — «Отписаться» из уведомления (реакция, подписка снята, сообщение удалено)
	actEpisodeAsk      = "pn"  // pn:<тайтл>:<назад> — ввести номер серии текстом
	actListMem         = "lm"  // lm — список в том виде, в каком его оставил пользователь (кнопка «Дневник» на главной)
	actListGenre       = "lg"  // lg:<жанр|0>:<раздел> — фильтр списка по жанру (целевое значение, 0 — все жанры); запоминается в API
	actListRating      = "lq"  // lq:<оценка|0>:<раздел> — фильтр списка по своей оценке (целевое значение, 0 — любые); запоминается в API
	actMangaMem        = "lmm" // lmm — то же для раздела «Манга»
	actSearchMedia     = "sk"  // sk:<sid>:<a|A> — раздел поиска: аниме или манга
	actMangaItem       = "ti"  // ti:<источник>:<id у источника>:<назад> — карточка манги, которой ещё нет в каталоге
	actMangaAdd        = "ai"  // ai:<источник>:<id у источника>:<p|w>:<назад> — добавить мангу из источника
	actVolume          = "v"   // v:<тайтл>:<том>:<назад> — отметить том манги (целевое значение)
	actVolumeAsk       = "vn"  // vn:<тайтл>:<назад> — ввести номер тома текстом
	actImportManga     = "imm" // импорт списка манги с Shikimori: просим ник
	actStatsView       = "sv"  // sv:<период a|y|m>:<раздел o|r|g|d> — панель статистики
	actStatsDrill      = "sd"  // sd:<g|r|s>:<значение> — переход из статистики в список с фильтром по жанру, оценке или статусу
	actStatusMenu      = "sm"  // sm:<тайтл>:<назад>
	actStatusSet       = "ss"  // ss:<тайтл>:<статус>:<назад>
	actStatusYes       = "sy"  // sy:<тайтл>:<назад> — подтверждено «вернуть в планы»
	actRateMenu        = "rm"  // rm:<тайтл>:<назад>
	actRateSet         = "rs"  // rs:<тайтл>:<0..10>:<назад>, 0 — снять оценку
	actNoteAsk         = "nt"  // nt:<тайтл>:<назад>
	actNoteClear       = "nx"  // nx:<тайтл>:<назад>
	actLinkMenu        = "lk"  // lk:<тайтл>:<назад> — «Изм.» у ссылки для просмотра: изменить или удалить
	actLinkAsk         = "la"  // la:<тайтл>:<назад> — ввести ссылку для просмотра текстом
	actLinkDel         = "ld"  // ld:<тайтл>:<назад> — удалить ссылку для просмотра
	actDelAsk          = "dl"  // dl:<тайтл>:<назад>
	actDelYes          = "dy"  // dy:<тайтл>:<назад>
	actStats           = "st"  // st:<a|y|m> — статистика за всё время / год / месяц (раздел «Обзор»)
	actSettings        = "se"  // настройки модуля
	actSetFlag         = "sf"  // sf:<p|n>:<0|1> — выставить флаг (абсолютное значение)
	actImport          = "im"  // экран импорта (источник или прогресс активной задачи)
	actImportSrc       = "ims" // выбран Shikimori: просим ник (кнопка прежних экранов остаётся рабочей)
	actImportKitsu     = "imk" // выбран Kitsu: просим ник
	actImportYummy     = "imy" // выбран YummyAnime: просим ник или id профиля
	actImportFile      = "imf" // импорт из файла MyAnimeList XML: просим прислать файл
	actImportHelp      = "imh" // как перенести список с других сайтов
	actImportRef       = "imr" // imr:<uuid> — обновить прогресс
	actHelp            = "help"
)

// Коды статусов в кнопках короче названий.
var statusCodes = map[string]string{"a": "", "p": "planned", "w": "watching", "c": "completed", "h": "on_hold", "d": "dropped"}

func statusCode(status string) string {
	for code, name := range statusCodes {
		if name == status && code != "a" {
			return code
		}
	}
	return "a"
}

func cbData(action string, args ...string) string {
	data := strings.Join(append([]string{action}, args...), ":")
	if len(data) > maxCallbackData {
		slog.Error("callback_data exceeds 64 bytes", "data", data)
		return actMenu
	}
	return data
}

type callback struct {
	Action string
	Args   []string
}

func (c callback) Arg(i int) string {
	if i < len(c.Args) {
		return c.Args[i]
	}
	return ""
}

// ID тайтла из аргумента; ноль — кнопка испорчена.
func (c callback) TitleID(i int) int64 {
	id, err := strconv.ParseInt(c.Arg(i), 10, 64)
	if err != nil || id <= 0 {
		return 0
	}
	return id
}

// IsFlag — аргумент i это целевое значение флага: «0» или «1».
func (c callback) IsFlag(i int) bool { return c.Arg(i) == "0" || c.Arg(i) == "1" }

func (c callback) Int(i int) (int, bool) {
	n, err := strconv.Atoi(c.Arg(i))
	return n, err == nil
}

// Сколько аргументов обязано быть у действия: данные другой формы считаем испорченными.
var arity = map[string]int{
	actMenu: 0, actList: 3, actSearchAsk: 0, actSearchPg: 2, actSourceSw: 2, actSearchMode: 2, actFranchise: 4, actFranchisePages: 5, actCardPages: 3, actFranchiseCard: 3, actFranchiseSrcAdd: 4, actMainOnlyCard: 4, actMainOnlyDiary: 3, actFranchiseView: 2, actFranchiseAdd: 2, actSourcePick: 2, actSourceSet: 3, actFranchiseSource: 4, actPrefSource: 1, actNop: 0, actSourceItem: 3, actSourceAdd: 4, actDubSet: 3, actDubList: 0, actTitle: 2, actInvite: 3, actKnownRead: 2, actAdd: 3, actProgress: 3,
	actResetAsk: 2, actResetYes: 2, actNotifyAll: 0, actNotifyMenu: 2, actNotifySet: 3, actNotifyDub: 3, actNotifyLead: 2, actNotifyOpen: 2, actNotifyOff: 1, actEpisodeAsk: 2, actListMem: 0, actMangaMem: 0, actListGenre: 2, actListRating: 2, actSearchMedia: 2, actMangaItem: 3, actMangaAdd: 4, actVolume: 3, actVolumeAsk: 2, actImportManga: 0, actStatsView: 2, actStatsDrill: 2, actStatusMenu: 2, actStatusSet: 3, actStatusYes: 2, actRateMenu: 2, actRateSet: 3, actNoteAsk: 2,
	actNoteClear: 2, actLinkMenu: 2, actLinkAsk: 2, actLinkDel: 2, actDelAsk: 2, actDelYes: 2, actStats: 1, actSettings: 0, actSetFlag: 2, actImport: 0, actImportSrc: 0, actImportKitsu: 0, actImportYummy: 0, actImportFile: 0, actImportHelp: 0, actImportRef: 1, actHelp: 0, actBack: 0,
	actFriends: 0, actFriendOpen: 1, actFriendDiary: 3, actFriendLevel: 2, actFriendAccept: 2, actFriendDelAsk: 1, actFriendDelYes: 1, actFriendBlkAsk: 1, actFriendBlkYes: 1,
	actInviteNew: 0, actShares: 0, actShareAccept: 1, actShareDecline: 1, actSharePick: 2, actShareSend: 3, actInviteYes: 1,
	actFriendsSet: 0, actFriendsLevel: 1, actFriendsAccept: 1,
}

// parseCallback разбирает данные кнопки; неизвестное действие или неверное число аргументов — ok=false.
func parseCallback(data string) (callback, bool) {
	if data == "" || len(data) > maxCallbackData {
		return callback{}, false
	}
	parts := strings.Split(data, ":")
	want, known := arity[parts[0]]
	// Кнопки прежних экранов поиска: sp:<страница> без sid (проверка устаревания к ним не применяется).
	if parts[0] == actSearchPg && len(parts) == 2 {
		parts = []string{actSearchPg, "", parts[1]}
	}
	// Кнопки прежнего дневника друга: ud:<связь> — первая страница вкладки «Все».
	if parts[0] == actFriendDiary && len(parts) == 2 {
		parts = []string{actFriendDiary, parts[1], "a", "1"}
	}
	// Прежние фильтры списка: lg:<жанр> и lq:<оценка> — раздел аниме.
	if (parts[0] == actListGenre || parts[0] == actListRating) && len(parts) == 2 {
		parts = append(parts, "a")
	}
	if !known || len(parts)-1 != want {
		return callback{}, false
	}
	return callback{Action: parts[0], Args: parts[1:]}, true
}

// ---------- токен происхождения («back») ----------
//
// Кнопка «← Назад» в ряду внизу экрана работает от стека навигации (`nav.go`, действие `bk`) и токена не использует. Токен остаётся в
// callback_data карточек и экранов франшизы как «откуда пришли»: по нему экран после действия, которое убирает сам экран (удаление записи),
// возвращается на список/поиск/франшизу, а не на карточку, которой уже нет, и по нему соседние карточки франшизы помнят исходный список.
// Стек для этого не годится: в нём лежат и сама удалённая карточка, и карточки, листаемые кнопками «Пред/След».

// back — куда вернуться из карточки: `m`, `l.<статус>.<сорт>.<стр>`, `s.<стр>`, `f.<источник>.<id>.<стр состава>.<стр поиска>`, `c.<тайтл>` или `v.<франшиза>.<откуда пришли в франшизу>` (откуда — `m`, `l.<статус>.<сорт>.<стр>` или `c.<тайтл>`).
func backList(status, sort string, page int) string {
	return backTab(statusCode(status), sort, page)
}

// backTab — то же по коду вкладки (раздел записан в нём).
func backTab(code, sort string, page int) string {
	return "l." + code + "." + sort + "." + strconv.Itoa(page)
}

func backSearch(page int) string { return "s." + strconv.Itoa(page) }

// backCallback превращает токен в callback_data кнопки «Назад»; неизвестный токен ведёт в меню.
func backCallback(token string) string {
	p := strings.Split(token, ".")
	switch {
	case len(p) == 4 && p[0] == "l" && validListArgs(p[1], p[2], p[3]):
		return cbData(actList, p[1], p[2], p[3])
	case len(p) == 1 && p[0] == "d":
		return actDubList
	case len(p) == 1 && p[0] == "na":
		return actNotifyAll
	case len(p) >= 3 && p[0] == "v" && isDigits(p[1]) && validOrigin(strings.Join(p[2:], ".")):
		// из карточки тайтла — назад на экран франшизы, откуда пришли: fv:<франшиза>:<исходный токен>
		return cbData(actFranchiseView, p[1], strings.Join(p[2:], "."))
	case len(p) >= 3 && p[0] == "n" && isDigits(p[1]) && validOrigin(strings.Join(p[2:], ".")):
		// назад в подменю «Уведомления» тайтла: nm:<тайтл>:<исходный токен>
		return cbData(actNotifyMenu, p[1], strings.Join(p[2:], "."))
	case len(p) == 2 && p[0] == "c" && isDigits(p[1]):
		// назад на карточку тайтла (откуда открыли франшизу); её собственный возврат — меню
		return cbData(actTitle, p[1], "m")
	case len(p) == 5 && p[0] == "f" && isSourceCode(p[1]) && isDigits(p[2]) && isPositive(p[3]) && isPositive(p[4]):
		return cbData(actFranchise, p[1], p[2], p[3], p[4])
	case len(p) == 2 && p[0] == "s" && isPositive(p[1]):
		return actSearchPg + ":" + p[1] // без sid: «назад» ведёт к текущему поиску пользователя
	}
	return actMenu
}

func validListArgs(st, sort, page string) bool {
	_, _, ok := listCode(st)
	return ok && (sort == "r" || sort == "n") && isPositive(page)
}

// isSourceCode — код источника в кнопке: строчные латинские буквы, не длиннее 16 символов.
func isSourceCode(s string) bool {
	if s == "" || len(s) > 16 {
		return false
	}
	for _, r := range s {
		if r < 'a' || r > 'z' {
			return false
		}
	}
	return true
}

// isDigits — идентификатор у источника в кнопке: от 1 до 12 цифр.
func isDigits(s string) bool {
	if s == "" || len(s) > 12 {
		return false
	}
	for _, r := range s {
		if r < '0' || r > '9' {
			return false
		}
	}
	return true
}

func atoi(s string) int {
	n, _ := strconv.Atoi(s)
	return n
}

// backFranchiseView — токен «назад» из карточки записи на экран франшизы дневника: `v.<франшиза>.<статус>.<сорт>.<стр>` (статус и сорт — коды списка).
func backFranchiseView(franchiseID int64, origin string) string {
	return "v." + strconv.FormatInt(franchiseID, 10) + "." + origin
}

// backCard — токен «назад» на карточку тайтла (экран франшизы открыт из карточки): `c.<тайтл>`.
func backCard(titleID int64) string { return "c." + strconv.FormatInt(titleID, 10) }

// validOrigin — откуда можно открыть экран франшизы: меню (`m`), страница списка дневника (`l.<статус>.<сорт>.<стр>`) или карточка тайтла (`c.<id>`).
func validOrigin(o string) bool {
	p := strings.Split(o, ".")
	switch {
	case o == "m":
		return true
	case len(p) == 4 && p[0] == "l":
		return validListArgs(p[1], p[2], p[3])
	case len(p) == 2 && p[0] == "c":
		return isDigits(p[1])
	}
	return false
}

func isPositive(s string) bool {
	n, err := strconv.Atoi(s)
	return err == nil && n >= 1 && n < 100000
}
