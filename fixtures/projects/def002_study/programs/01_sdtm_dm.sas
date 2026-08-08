/****************************************************************************/
/* 01_sdtm_dm.sas                                                            */
/* Demographics. RAW.DEMOG -> SDTM.DM.                                       */
/****************************************************************************/

data sdtm.dm;
	set raw.demog;

	usubjid = catx("-", "DEF-002", strip(subjid));
	length arm $20;
	if trt01p = "A" then arm = "PLACEBO";
	else if trt01p = "B" then arm = "DEF 10 MG";
	else if trt01p = "C" then arm = "DEF 20 MG";

	rficdt = input(icdate, yymmdd10.);
	rfstdtc = put(rficdt, is8601da.);

	format rficdt yymmdd10.;
run;

proc sort data=sdtm.dm;
	by usubjid;
run;
