package apiclient

import "context"

// Статусы сайта у ссылки «где смотрел». Ссылки отклонённых сайтов API не хранит (они удаляются, новые отвечают 409), поэтому у ссылки
// бывают только эти два.
const (
	SitePending  = "pending"
	SiteApproved = "approved"
)

// WatchLinkGet — ссылка записи дневника; (nil, nil), если ссылки нет.
func (h *Hub) WatchLinkGet(ctx context.Context, titleID int64) (*WatchLink, error) {
	r, err := h.c.GetWatchLinkWithResponse(ctx, titleID)
	if err != nil {
		return nil, err
	}
	if r.StatusCode() == 404 {
		return nil, nil
	}
	return decode[WatchLink](r.Body, r.StatusCode())
}

// WatchLinkPut сохраняет (заменяет) ссылку. Адрес не годится — *APIError с кодом invalid_payload; сайт отклонён модерацией — код conflict (detail site_rejected).
func (h *Hub) WatchLinkPut(ctx context.Context, titleID int64, url string) (*WatchLink, error) {
	r, err := h.c.PutWatchLinkWithResponse(ctx, titleID, PutWatchLink{Url: url})
	if err != nil {
		return nil, err
	}
	return decode[WatchLink](r.Body, r.StatusCode())
}

// WatchLinkDelete убирает ссылку (идемпотентно).
func (h *Hub) WatchLinkDelete(ctx context.Context, titleID int64) error {
	r, err := h.c.DeleteWatchLinkWithResponse(ctx, titleID)
	if err != nil {
		return err
	}
	if s := r.StatusCode(); s < 200 || s > 299 {
		return parseProblem(s, r.Body)
	}
	return nil
}

// SiteVerdict выносит вердикт по сайту от имени админа чата (только токен бота модерации). Если по сайту уже решено,
// в ответе Changed == false и действующее решение в Status.
func (h *Hub) SiteVerdict(ctx context.Context, siteID, moderatorTelegramID int64, approve bool) (*SiteReview, error) {
	v := Reject
	if approve {
		v = Approve
	}
	r, err := h.c.PutSiteVerdictWithResponse(ctx, siteID, PutVerdict{Verdict: v, ModeratorTelegramId: moderatorTelegramID})
	if err != nil {
		return nil, err
	}
	return decode[SiteReview](r.Body, r.StatusCode())
}
