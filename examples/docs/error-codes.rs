use poli_page::{error_codes, Error};

pub fn handle(err: &Error) {
    match err.code() {
        error_codes::PROJECT_NOT_FOUND | error_codes::PROJECT_NOT_IN_ENVIRONMENT => {
            /* the project is not published in this key's environment */
        }
        error_codes::TEMPLATE_NOT_FOUND => { /* show 404 */ }
        error_codes::ORGANIZATION_PAYMENT_GRACE => { /* "Billing is past due." */ }
        error_codes::ORGANIZATION_CANCELLED => { /* "Subscription cancelled." */ }
        error_codes::DOCUMENT_GONE => { /* the document was deleted */ }
        _ => { /* fall through to predicate-based handling above */ }
    }
}
