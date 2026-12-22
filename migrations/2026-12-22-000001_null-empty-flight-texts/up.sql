-- The flight form used to store an empty comment as an empty string instead
-- of NULL. Also clear the URLs, in case other clients sent empty ones. (The
-- `tracktype` domain doesn't allow empty strings.)
UPDATE flights SET comment = NULL WHERE trim(comment) = '';
UPDATE flights SET video_url = NULL WHERE trim(video_url) = '';
UPDATE flights SET xcontest_url = NULL WHERE trim(xcontest_url) = '';
