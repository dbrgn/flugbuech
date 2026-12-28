#![allow(unused_imports)]

table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    flights (id) {
        id -> Int4,
        number -> Nullable<Int4>,
        user_id -> Int4,
        glider_id -> Nullable<Int4>,
        launch_at -> Nullable<Int4>,
        landing_at -> Nullable<Int4>,
        launch_time -> Nullable<Timestamptz>,
        landing_time -> Nullable<Timestamptz>,
        track_distance -> Nullable<Float4>,
        xcontest_tracktype -> Nullable<Text>,
        xcontest_distance -> Nullable<Float4>,
        xcontest_url -> Nullable<Text>,
        comment -> Nullable<Text>,
        video_url -> Nullable<Text>,
        created_at -> Timestamptz,
        hikeandfly -> Bool,
        launch_date -> Nullable<Date>,
    }
}

table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    glider_event_documents (id) {
        id -> Int4,
        glider_event_id -> Int4,
        filename -> Text,
        content_type -> Text,
        size_bytes -> Int4,
        uploaded_at -> Timestamptz,
        data -> Bytea,
    }
}

table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    glider_events (id) {
        id -> Int4,
        glider_id -> Int4,
        event_type -> Text,
        event_date -> Date,
        performed_by -> Nullable<Text>,
        cost -> Nullable<Int4>,
        cost_currency -> Nullable<Text>,
        notes -> Nullable<Text>,
        flight_id -> Nullable<Int4>,
        counts_for_next_inspection -> Bool,
        next_inspection_months -> Nullable<Int4>,
        next_inspection_hours -> Nullable<Int4>,
    }
}

table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    gliders (id) {
        id -> Int4,
        user_id -> Int4,
        model -> Varchar,
        manufacturer -> Varchar,
        since -> Nullable<Date>,
        until -> Nullable<Date>,
        source -> Nullable<Text>,
        cost -> Nullable<Int4>,
        cost_currency -> Nullable<Text>,
        comment -> Nullable<Text>,
        serial_number -> Nullable<Text>,
        size -> Nullable<Text>,
        color -> Nullable<Text>,
        certification -> Nullable<Text>,
        weight_range -> Nullable<Text>,
        year_of_manufacture -> Nullable<Int4>,
        prior_flights -> Nullable<Int4>,
        prior_hours -> Nullable<Int4>,
    }
}

table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    igcs (flight_id) {
        flight_id -> Int4,
        data -> Bytea,
    }
}

table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    locations (id) {
        id -> Int4,
        name -> Text,
        country -> Bpchar,
        elevation -> Int4,
        user_id -> Int4,
        geog -> Nullable<Geography>,
    }
}

table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    spatial_ref_sys (srid) {
        srid -> Int4,
        auth_name -> Nullable<Varchar>,
        auth_srid -> Nullable<Int4>,
        srtext -> Nullable<Varchar>,
        proj4text -> Nullable<Varchar>,
    }
}

table! {
    use diesel::sql_types::*;
    use postgis_diesel::sql_types::*;

    users (id) {
        id -> Int4,
        username -> Varchar,
        password -> Text,
        last_glider_id -> Nullable<Int4>,
        email -> Text,
        signed_up -> Timestamptz,
        news_opt_in -> Bool,
        default_currency -> Nullable<Text>,
    }
}

joinable!(flights -> gliders (glider_id));
joinable!(glider_event_documents -> glider_events (glider_event_id));
joinable!(glider_events -> flights (flight_id));
joinable!(glider_events -> gliders (glider_id));
joinable!(flights -> users (user_id));
joinable!(igcs -> flights (flight_id));
joinable!(locations -> users (user_id));

allow_tables_to_appear_in_same_query!(
    flights,
    glider_event_documents,
    glider_events,
    gliders,
    igcs,
    locations,
    spatial_ref_sys,
    users,
);
