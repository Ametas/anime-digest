package forum

import (
	"errors"
	"testing"
)

func TestTopicErrorsAreToldApart(t *testing.T) {
	gone, closed := errors.New("Bad Request: message thread not found"), errors.New("Bad Request: TOPIC_CLOSED")
	if !Gone(gone) || Closed(gone) || !Closed(closed) || Gone(closed) {
		t.Error("удалённый и закрытый топик перепутаны")
	}
	if other := errors.New("Forbidden: bot was kicked"); Gone(other) || Closed(other) || Gone(nil) || Closed(nil) {
		t.Error("прочие ошибки и их отсутствие топика не касаются")
	}
}
