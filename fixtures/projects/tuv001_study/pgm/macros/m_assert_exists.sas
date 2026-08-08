/*****************************************************************************/
/* m_assert_exists.sas - Guard: stop the driver if a dataset was not built  */
/* or came back empty, instead of letting every downstream step run against */
/* a missing input and fail somewhere less obvious than where it started.  */
/*****************************************************************************/

%macro m_assert_exists(data=, minobs=1);
	%local dsid nobs rc;
	%let dsid = %sysfunc(open(&data));
	%if &dsid = 0 %then %do;
		%put ERROR: &data does not exist.;
		%abort cancel;
	%end;
	%let nobs = %sysfunc(attrn(&dsid, nobs));
	%let rc = %sysfunc(close(&dsid));
	%if &nobs < &minobs %then %do;
		%put ERROR: &data has &nobs observations, expected at least &minobs.;
		%abort cancel;
	%end;
%mend m_assert_exists;
