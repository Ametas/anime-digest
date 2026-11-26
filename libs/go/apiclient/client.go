// Package apiclient — Go-клиент к API. Файл client.gen.go генерируется командой `make gen`
// из contracts/openapi.yaml, руками его не правим; здесь только обвязка: токен сервиса, заголовки из контекста
// и типизированная работа с ошибками problem+json (см. hub.go).
package apiclient

//go:generate sh -c "cd ../../../deploy/codegen && GOWORK=off go tool oapi-codegen -config ../../libs/go/apiclient/oapi-codegen.yaml -o ../../libs/go/apiclient/client.gen.go ../../contracts/openapi.yaml"

import (
	"context"
	"net/http"
	"strconv"
	"time"
)

// Заголовки API.
const (
	ServiceTokenHeader = "X-Service-Token"
	OnBehalfOfHeader   = "X-On-Behalf-Of"
	RequestIDHeader    = "X-Request-Id"
	ReferralCodeHeader = "X-Referral-Code"
)

type ctxKey int

const (
	userKey ctxKey = iota
	requestIDKey
	referralKey
)

// WithUser задаёт пользователя (Telegram id), от имени которого бот вызывает API (`X-On-Behalf-Of`).
func WithUser(ctx context.Context, telegramID int64) context.Context {
	return context.WithValue(ctx, userKey, telegramID)
}

// WithRequestID задаёт сквозной идентификатор запроса (`X-Request-Id`): один на апдейт Telegram.
func WithRequestID(ctx context.Context, id string) context.Context {
	return context.WithValue(ctx, requestIDKey, id)
}

// WithReferralCode передаёт код приглашения из `/start ref_<код>`. API учитывает его, только если этот запрос создаёт пользователя.
func WithReferralCode(ctx context.Context, code string) context.Context {
	return context.WithValue(ctx, referralKey, code)
}

// UserFrom возвращает Telegram id из контекста.
func UserFrom(ctx context.Context) (int64, bool) {
	id, ok := ctx.Value(userKey).(int64)
	return id, ok && id > 0
}

// ReferralFrom возвращает код приглашения из контекста.
func ReferralFrom(ctx context.Context) string {
	code, _ := ctx.Value(referralKey).(string)
	return code
}

// RequestIDFrom возвращает идентификатор запроса из контекста.
func RequestIDFrom(ctx context.Context) string {
	id, _ := ctx.Value(requestIDKey).(string)
	return id
}

// New создаёт клиент, который подписывает каждый запрос токеном сервиса и добавляет заголовки из контекста.
func New(baseURL, serviceToken string) (*ClientWithResponses, error) {
	return NewWithHTTPClient(baseURL, serviceToken, &http.Client{Timeout: 10 * time.Second})
}

// NewWithHTTPClient — то же с явным HTTP-клиентом (в тестах).
func NewWithHTTPClient(baseURL, serviceToken string, httpClient HttpRequestDoer) (*ClientWithResponses, error) {
	return NewClientWithResponses(baseURL,
		WithHTTPClient(httpClient),
		WithRequestEditorFn(func(ctx context.Context, req *http.Request) error {
			req.Header.Set(ServiceTokenHeader, serviceToken)
			if id, ok := UserFrom(ctx); ok {
				req.Header.Set(OnBehalfOfHeader, strconv.FormatInt(id, 10))
			}
			if rid := RequestIDFrom(ctx); rid != "" {
				req.Header.Set(RequestIDHeader, rid)
			}
			if code, _ := ctx.Value(referralKey).(string); code != "" {
				req.Header.Set(ReferralCodeHeader, code)
			}
			return nil
		}),
	)
}
