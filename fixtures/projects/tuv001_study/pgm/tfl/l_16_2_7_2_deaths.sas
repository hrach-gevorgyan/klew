/*****************************************************************************/
/* l_16_2_7_2_deaths.sas - Listing of Deaths                               */
/* ADAM.ADSL -> l_16_2_7_2_deaths.rtf                                       */
/*****************************************************************************/

%include "pgm/config/study_setup.sas";
%include "pgm/config/study_formats.sas";
%include "pgm/macros/m_std_titles.sas";

proc sort data=adam.adsl (where=(dthfl = "Y")) out=work.deaths_list;
	by trt01p usubjid;
run;

%m_std_open(dest="output/listings/l_16_2_7_2_deaths.rtf", title1=%str(Listing 16.2.7.2  Deaths (Safety Population)));

proc report data=work.deaths_list nowd;
	column trt01p usubjid dthdt eosstt dcsreas;
	define trt01p  / order "Treatment" format=$trtf.;
	define usubjid / order "Subject";
	define dthdt     / display "Date of Death" format=date9.;
	define eosstt      / display "End of Study Status";
	define dcsreas       / display "Discontinuation Reason";
run;

%m_std_close;
