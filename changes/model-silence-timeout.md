Fixed
A model call whose stream goes silent fails after the model timeout as "the provider sent nothing for N s", and is tried again when none of its answer was shown yet; a model timeout above 120 seconds is no longer cut at 120 by the connection.
