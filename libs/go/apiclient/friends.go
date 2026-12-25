package apiclient

import "context"

// Друзья (docs/friends-design.md). Все ответы — по правилам приватности API: бот ничего не вычисляет сам.
// Приглашение недействительно по любой причине: IsCode(err, "invite_invalid"); чужой, заблокированный и несуществующий друг: IsCode(err, "not_found").

func status2xx(s int) bool { return s >= 200 && s <= 299 }

// Friends — список друзей и занятые места.
func (h *Hub) Friends(ctx context.Context) (*FriendList, error) {
	r, err := h.c.ListFriendsWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[FriendList](r.Body, r.StatusCode())
}

// Friend — один друг по link_id.
func (h *Hub) Friend(ctx context.Context, linkID int64) (*FriendItem, error) {
	r, err := h.c.GetFriendWithResponse(ctx, linkID)
	if err != nil {
		return nil, err
	}
	return decode[FriendItem](r.Body, r.StatusCode())
}

// FriendRemove удаляет друга (идемпотентность — на стороне API: повтор — not_found).
func (h *Hub) FriendRemove(ctx context.Context, linkID int64) error {
	r, err := h.c.RemoveFriendWithResponse(ctx, linkID)
	if err != nil {
		return err
	}
	if !status2xx(r.StatusCode()) {
		return parseProblem(r.StatusCode(), r.Body)
	}
	return nil
}

// FriendBlock блокирует друга: связь снимается, заблокированному ничего не сообщается.
func (h *Hub) FriendBlock(ctx context.Context, linkID int64) error {
	r, err := h.c.BlockFriendWithResponse(ctx, linkID)
	if err != nil {
		return err
	}
	if !status2xx(r.StatusCode()) {
		return parseProblem(r.StatusCode(), r.Body)
	}
	return nil
}

// FriendPrefs задаёт целевые значения: уровень, который я показываю другу (PrefLevelInherit — «как у всех»), и приём его рекомендаций (nil — не менять).
func (h *Hub) FriendPrefs(ctx context.Context, linkID int64, level *PrefLevel, acceptShares *bool) (*FriendItem, error) {
	r, err := h.c.PutFriendPrefsWithResponse(ctx, linkID, PutPrefs{Level: level, AcceptShares: acceptShares})
	if err != nil {
		return nil, err
	}
	return decode[FriendItem](r.Body, r.StatusCode())
}

// FriendDiary — дневник друга в пределах выданного им уровня; клиент не кеширует ответ.
func (h *Hub) FriendDiary(ctx context.Context, linkID int64, media MediaType, status *Status, cursor string, limit int64) (*FriendDiary, error) {
	p := &GetFriendDiaryParams{Limit: &limit, Status: status, Media: inMedia[GetFriendDiaryParamsMedia](media)}
	if cursor != "" {
		p.Cursor = &cursor
	}
	r, err := h.c.GetFriendDiaryWithResponse(ctx, linkID, p)
	if err != nil {
		return nil, err
	}
	return decode[FriendDiary](r.Body, r.StatusCode())
}

// FriendInviteCreate создаёт приглашение; код возвращается один раз.
func (h *Hub) FriendInviteCreate(ctx context.Context) (*InviteCreated, error) {
	r, err := h.c.CreateFriendInviteWithResponse(ctx, CreateInvite{})
	if err != nil {
		return nil, err
	}
	return decode[InviteCreated](r.Body, r.StatusCode())
}

// FriendInvitePreview показывает, кто приглашает, не создавая связи.
func (h *Hub) FriendInvitePreview(ctx context.Context, code string) (*InvitePreview, error) {
	r, err := h.c.PreviewFriendInviteWithResponse(ctx, CodeBody{Code: code})
	if err != nil {
		return nil, err
	}
	return decode[InvitePreview](r.Body, r.StatusCode())
}

// FriendInviteAccept принимает приглашение осознанно (после предпросмотра); повтор безопасен.
func (h *Hub) FriendInviteAccept(ctx context.Context, code string) (*AcceptResult, error) {
	r, err := h.c.AcceptFriendInviteWithResponse(ctx, CodeBody{Code: code})
	if err != nil {
		return nil, err
	}
	return decode[AcceptResult](r.Body, r.StatusCode())
}

// ShareSend отправляет другу тайтл (без текста). Недоступный тайтл: IsCode(err, "share_unavailable"); суточный лимит: IsCode(err, "limit_exceeded").
func (h *Hub) ShareSend(ctx context.Context, linkID, titleID int64) (*SendResult, error) {
	r, err := h.c.SendFriendShareWithResponse(ctx, linkID, SendShare{TitleId: titleID})
	if err != nil {
		return nil, err
	}
	return decode[SendResult](r.Body, r.StatusCode())
}

// SharesIncoming — ожидающие ответа рекомендации.
func (h *Hub) SharesIncoming(ctx context.Context) ([]IncomingShare, error) {
	r, err := h.c.ListIncomingSharesWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	v, err := decode[[]IncomingShare](r.Body, r.StatusCode())
	if err != nil {
		return nil, err
	}
	return *v, nil
}

// ShareAccept добавляет присланный тайтл в дневник по обычным правилам (лимит, дубли).
func (h *Hub) ShareAccept(ctx context.Context, shareID int64) (*ShareAcceptResult, error) {
	r, err := h.c.AcceptFriendShareWithResponse(ctx, shareID)
	if err != nil {
		return nil, err
	}
	return decode[ShareAcceptResult](r.Body, r.StatusCode())
}

// ShareDecline отклоняет рекомендацию; отправитель об этом не узнаёт.
func (h *Hub) ShareDecline(ctx context.Context, shareID int64) error {
	r, err := h.c.DeclineFriendShareWithResponse(ctx, shareID)
	if err != nil {
		return err
	}
	if !status2xx(r.StatusCode()) {
		return parseProblem(r.StatusCode(), r.Body)
	}
	return nil
}

// FriendSettings — общие настройки друзей: как меня видят друзья, общий приём рекомендаций и общий уровень показа.
func (h *Hub) FriendSettings(ctx context.Context) (*FriendSettings, error) {
	r, err := h.c.GetFriendSettingsWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	return decode[FriendSettings](r.Body, r.StatusCode())
}

// FriendSettingsPut меняет общие настройки: имя (alias) и приём передаются целиком, общий уровень nil — не менять.
func (h *Hub) FriendSettingsPut(ctx context.Context, alias *string, acceptShares bool, level *Level) (*FriendSettings, error) {
	r, err := h.c.PutFriendSettingsWithResponse(ctx, PutFriendSettings{Alias: alias, AcceptShares: acceptShares, DefaultLevel: level})
	if err != nil {
		return nil, err
	}
	return decode[FriendSettings](r.Body, r.StatusCode())
}

// FriendsUnnamed — Telegram-идентификаторы друзей без имени: бот спрашивает их имена у Telegram. Пользователю идентификаторы не показываются.
func (h *Hub) FriendsUnnamed(ctx context.Context) ([]int64, error) {
	r, err := h.c.ListUnnamedFriendsWithResponse(ctx)
	if err != nil {
		return nil, err
	}
	v, err := decode[UnnamedFriends](r.Body, r.StatusCode())
	if err != nil {
		return nil, err
	}
	ids := make([]int64, 0, len(v.Items))
	for _, it := range v.Items {
		ids = append(ids, it.TelegramId)
	}
	return ids, nil
}

// FriendsNamesPut записывает имена друзей, полученные у Telegram; возвращает число записанных (известные имена API не перезаписывает).
func (h *Hub) FriendsNamesPut(ctx context.Context, names []TelegramName) (int64, error) {
	r, err := h.c.PutFriendNamesWithResponse(ctx, PutNames{Items: names})
	if err != nil {
		return 0, err
	}
	v, err := decode[NamesSaved](r.Body, r.StatusCode())
	if err != nil {
		return 0, err
	}
	return v.Saved, nil
}
