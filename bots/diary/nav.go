package main

// Навигация: стек экранов и аддитивный ряд «← Назад · :home: Меню».
//
// Каждый экран открывает кнопка с callback_data; эти данные и есть «адрес» экрана. Бот помнит адрес текущего экрана и стек предыдущих
// (Redis, до navDepth). Кнопка «Назад» (`bk`) снимает верх стека и повторяет тот адрес — человек возвращается именно на предыдущий экран,
// с актуальными данными, а не на «вшитый» в кнопку. Экраны не рисуют «Назад» и «Меню» сами: их добавляет `withNav` внизу любого экрана
// (кроме главного меню) единообразно и всегда в одном порядке.

import (
	"context"

	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

const (
	actBack  = "bk" // назад: на предыдущий экран стека
	navDepth = 20   // глубина стека
)

// inPlace — кнопки, которые меняют данные текущего экрана и перерисовывают его же: адрес экрана и стек они не двигают.
var inPlace = map[string]bool{
	actNop: true, actBack: true,
	actVolume: true, actInvite: true, actKnownRead: true, actMangaAdd: true, actSearchMedia: true,
	actProgress: true, actResetYes: true, actStatusSet: true, actStatusYes: true, actRateSet: true, actAdd: true, actSourceAdd: true,
	actNoteClear: true, actDelYes: true, actSetFlag: true, actPrefSource: true, actSourceSet: true, actFranchiseSource: true,
	actNotifySet: true, actNotifyDub: true, actNotifyOpen: true, actNotifyOff: true, actDubSet: true,
	actListGenre: true, actListRating: true, actMainOnlyCard: true, actMainOnlyDiary: true, actFranchiseAdd: true, actFranchiseSrcAdd: true,
	actSourceSw: true, actSearchMode: true, actFranchisePages: true, actCardPages: true,
	actFriendLevel: true, actFriendAccept: true, actShareAccept: true, actShareDecline: true, actShareSend: true,
	actFriendDelYes: true, actFriendBlkYes: true, actInviteYes: true, actFriendsLevel: true, actFriendsAccept: true,
}

// NavStore — адрес текущего экрана и стек предыдущих.
type NavStore interface {
	NavPush(ctx context.Context, user int64, data string) error
	NavPop(ctx context.Context, user int64) (string, bool, error)
	NavPeek(ctx context.Context, user int64) (string, bool, error)
	NavCurrent(ctx context.Context, user int64) (string, error)
	NavSetCurrent(ctx context.Context, user int64, data string) error
	NavReset(ctx context.Context, user int64, current string) error
}

// isLinkScreen — экран ссылки «где смотрел» (меню, ввод, удаление): временный, он не должен оставаться в пути «Назад».
func isLinkScreen(data string) bool {
	cb, ok := parseCallback(data)
	return ok && (cb.Action == actLinkMenu || cb.Action == actLinkAsk || cb.Action == actLinkDel)
}

// navLeaveLink — человек уходит с экрана ссылки обратно на карточку (сохранил, удалил, отменил): экраны ссылки снимаются со стека, адрес
// карточки, с которой он пришёл, снова текущий. Иначе «Назад» вёл бы на ту же карточку (или на экран ссылки). Возвращает новый текущий адрес.
func (b *Bot) navLeaveLink(ctx context.Context, s *botmw.Session) string {
	for {
		d, ok, _ := b.store.NavPop(ctx, s.TelegramID)
		if !ok {
			return ""
		}
		if !isLinkScreen(d) {
			_ = b.store.NavSetCurrent(ctx, s.TelegramID, d)
			return d
		}
	}
}

// navEnter — человек перешёл на экран с адресом data: прежний экран уходит в стек. Повторный вход на тот же экран стек не растит.
func (b *Bot) navEnter(ctx context.Context, s *botmw.Session, data string) {
	cur, _ := b.store.NavCurrent(ctx, s.TelegramID)
	if isLinkScreen(cur) {
		cur = b.navLeaveLink(ctx, s)
	}
	if cur != "" && cur != data {
		_ = b.store.NavPush(ctx, s.TelegramID, cur)
	}
	_ = b.store.NavSetCurrent(ctx, s.TelegramID, data)
}

// navReset — главное меню (или команда): стек пуст, текущий экран — data.
func (b *Bot) navReset(ctx context.Context, s *botmw.Session, data string) {
	_ = b.store.NavReset(ctx, s.TelegramID, data)
}

// trackNav учитывает нажатие кнопки до выполнения: кнопки-переходы двигают стек, кнопки правки на месте — нет.
func (b *Bot) trackNav(ctx context.Context, s *botmw.Session, cb callback) {
	if inPlace[cb.Action] || cb.Action == actMenu {
		return
	}
	b.navEnter(ctx, s, cbData(cb.Action, cb.Args...))
}

// goBack выполняет «Назад»: повторяет адрес, снятый с верха стека (стек пуст — главное меню).
func (b *Bot) goBack(ctx context.Context, s *botmw.Session, cur msgRef) string {
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	data, ok, _ := b.store.NavPop(ctx, s.TelegramID)
	prev, parsed := parseCallback(data)
	if !ok || !parsed || prev.Action == actMenu {
		b.showMenu(ctx, s, cur)
		return ""
	}
	_ = b.store.NavSetCurrent(ctx, s.TelegramID, data)
	return b.route(ctx, s, cur, prev)
}

// navPrev — адрес предыдущего экрана (верх стека); пусто, если вернуться некуда.
func (b *Bot) navPrev(ctx context.Context, s *botmw.Session) string {
	data, _, _ := b.store.NavPeek(ctx, s.TelegramID)
	return data
}

// withNav — аддитивный обработчик: добавляет внизу экрана ряд «← Назад · :home: Меню» (всегда в этом порядке). prev — адрес предыдущего экрана:
// «Назад» ведёт к нему; если вернуться некуда, «Назад» ведёт в главное меню, как «Меню».
func withNav(lang string, v View, prev string) View {
	back := actBack
	if prev == "" {
		back = actMenu
	}
	v.Rows = append(append([][]Button{}, v.Rows...), row(
		Button{Text: i18n.T(lang, "diary.btn_back"), Data: back},
		Button{Text: i18n.T(lang, "diary.btn_menu"), Data: actMenu},
	))
	return v
}
